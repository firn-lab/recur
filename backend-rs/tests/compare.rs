//! Vergleichstest: dasselbe Szenario gegen das Spring- und das Rust-Backend.
//!
//! Der Test ist mit `#[ignore]` markiert, weil er Java 25, Gradle und viel Zeit
//! braucht (Spring-Build und -Start). Aufruf:
//!
//! ```text
//! cargo test --test compare -- --ignored --nocapture
//! ```
//!
//! Ablauf:
//!
//! 1. Zwei leere Datenbanken auf dem Test-Server: die von `#[sqlx::test]`
//!    (bekommt die Rust-Migrationen) und eine zweite, in der Spring sein Schema
//!    per `ddl-auto=update` selbst anlegt.
//! 2. Spring wird als Jar gebaut (`./gradlew bootJar`) und als eigener Prozess
//!    gestartet. Die Authentifizierung läuft dort über ein selbst signiertes
//!    `access_token`-Cookie (HS256), bei Rust über ein Token des Mock-Clerk.
//! 3. Jeder Schritt des Szenarios geht an beide Backends. Die Antworten werden
//!    normalisiert (IDs, Zeitstempel, Zahlenformat) und Feld für Feld verglichen.
//! 4. Unterschiede, die in [`KNOWN_DIFFS`] stehen, werden nur gemeldet. Jeder
//!    andere Unterschied lässt den Test fehlschlagen.

mod common;

use std::{
    collections::HashMap,
    path::PathBuf,
    process::{Child, Command},
    str::FromStr,
    time::{Duration, Instant},
};

use chrono::{DateTime, SecondsFormat, Utc};
use common::{MockClerk, app_pool, send};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use recur_backend::{AppState, db};
use serde_json::{Value, json};
use sqlx::{
    AssertSqlSafe, ConnectOptions, Connection, PgConnection, PgPool, postgres::PgConnectOptions,
    raw_sql,
};

/// Bekannte, gewollte Unterschiede: `(Schritt, JSON-Pfad, Begründung)`.
///
/// `Schritt` ist der Name im Szenario. `*` gilt für jeden Schritt, `create*` für
/// alle Schritte mit diesem Präfix. Der Pfad ist
/// der Pfad im JSON (`progress`, `completions[0]`), `$status` steht für den
/// HTTP-Status und `$body` für einen Body, der ganz anders aufgebaut ist.
const KNOWN_DIFFS: &[(&str, &str, &str)] = &[
    (
        "*",
        "error",
        "Spring nutzt eigene Kurztexte, Rust den HTTP-Statustext. Das Frontend liest nur `message`",
    ),
    (
        "*",
        "path",
        "Rust-Fehlerantworten enthalten kein `path`. Das Frontend liest nur `message`",
    ),
    (
        "create*",
        "amountDid",
        "Spring liefert beim Anlegen null, Rust den berechneten Wert",
    ),
    (
        "create*",
        "daysInSpan",
        "Spring liefert beim Anlegen null, Rust den berechneten Wert",
    ),
    (
        "patch*",
        "amountDid",
        "Spring liefert nach PATCH null, Rust den berechneten Wert",
    ),
    (
        "archivieren",
        "amountDid",
        "Spring liefert nach PATCH null, Rust den berechneten Wert",
    ),
    (
        "create ohne Name",
        "message",
        "Die Feldfehler stehen bei Spring in Hash-Reihenfolge, bei Rust sortiert",
    ),
    (
        "get ungültige id",
        "message",
        "Spring meldet englisch, Rust deutsch",
    ),
    (
        "complete ungültiges Datum",
        "message",
        "Spring meldet englisch, Rust deutsch",
    ),
    (
        "delete nicht archiviert",
        "$body",
        "Spring antwortet 403 ohne Body, Rust mit JSON-Fehlertext",
    ),
    (
        "delete all",
        "$status",
        "Spring antwortet mit 500 (deleteByOwner läuft ohne Transaktion), Rust löscht alle Tasks",
    ),
    (
        "delete all",
        "$body",
        "Folge des Spring-Fehlers beim Löschen aller Tasks",
    ),
    (
        "list nach delete all",
        "$body",
        "Folge des Spring-Fehlers beim Löschen aller Tasks",
    ),
];

/// Ein Schritt des Szenarios.
struct Step {
    /// Name für die Ausgabe und für [`KNOWN_DIFFS`].
    name: &'static str,
    method: &'static str,
    /// Pfad mit Platzhaltern wie `{a}` für die ID des gespeicherten Tasks `a`.
    path: String,
    body: Option<Value>,
    /// Speichert die `id` der Antwort unter diesem Namen (nur bei Erfolg).
    save_as: Option<&'static str>,
}

fn step(name: &'static str, method: &'static str, path: &str, body: Option<Value>) -> Step {
    Step {
        name,
        method,
        path: path.to_string(),
        body,
        save_as: None,
    }
}

fn create(name: &'static str, save_as: &'static str, body: Value) -> Step {
    Step {
        save_as: Some(save_as),
        ..step(name, "POST", "/api/task", Some(body))
    }
}

/// Task-Body wie ihn das Frontend schickt.
fn task(name: &str, frequency: &str, days_until: i64) -> Value {
    json!({
        "name": name,
        "category": "PERSONAL",
        "frequency": frequency,
        "description": "Vergleichstest",
        "dateUntil": (Utc::now() + chrono::Duration::days(days_until)).to_rfc3339(),
    })
}

fn day(offset: i64) -> String {
    (Utc::now().date_naive() + chrono::Duration::days(offset)).to_string()
}

/// Das Szenario deckt alle Task-Endpunkte ab, inklusive der Fehlerfälle.
fn scenario() -> Vec<Step> {
    vec![
        step("list leer", "GET", "/api/task", None),
        create("create daily", "a", task("Lesen", "DAILY", 10)),
        create("create once", "b", task("Steuern", "ONCE", 5)),
        create("create weekly", "c", task("Sport", "WEEKLY", 30)),
        step("create ohne Name", "POST", "/api/task", Some(json!({}))),
        step(
            "create Name zu kurz",
            "POST",
            "/api/task",
            Some(task("x", "DAILY", 3)),
        ),
        step("list", "GET", "/api/task", None),
        step("get", "GET", "/api/task/{a}", None),
        step(
            "get unbekannt",
            "GET",
            "/api/task/00000000-0000-0000-0000-000000000000",
            None,
        ),
        step("get ungültige id", "GET", "/api/task/keine-uuid", None),
        step(
            "patch Name",
            "PATCH",
            "/api/task/{a}",
            Some(json!({ "name": "Mehr lesen", "description": "Neu" })),
        ),
        step(
            "patch Name zu kurz",
            "PATCH",
            "/api/task/{a}",
            Some(json!({ "name": "x" })),
        ),
        step(
            "patch favorite",
            "PATCH",
            "/api/task/{a}",
            Some(json!({ "isFavorite": true })),
        ),
        step("list favorite", "GET", "/api/task?favorite=true", None),
        step(
            "complete heute",
            "PUT",
            &format!("/api/task/{{a}}/completions/{}", day(0)),
            None,
        ),
        step(
            "complete heute doppelt",
            "PUT",
            &format!("/api/task/{{a}}/completions/{}", day(0)),
            None,
        ),
        step(
            "complete Zukunft",
            "PUT",
            &format!("/api/task/{{a}}/completions/{}", day(2)),
            None,
        ),
        step(
            "complete vor Erstellung",
            "PUT",
            &format!("/api/task/{{a}}/completions/{}", day(-3)),
            None,
        ),
        step(
            "complete ungültiges Datum",
            "PUT",
            "/api/task/{a}/completions/morgen",
            None,
        ),
        step(
            "complete once",
            "PUT",
            &format!("/api/task/{{b}}/completions/{}", day(0)),
            None,
        ),
        step("get once erledigt", "GET", "/api/task/{b}", None),
        step(
            "uncomplete heute",
            "DELETE",
            &format!("/api/task/{{a}}/completions/{}", day(0)),
            None,
        ),
        step("get nach uncomplete", "GET", "/api/task/{a}", None),
        step(
            "lead time setzen",
            "PUT",
            "/api/task/{a}/reminder-lead-time",
            Some(json!({ "reminderLeadTime": "SIX_HOURS" })),
        ),
        step(
            "lead time zurücksetzen",
            "PUT",
            "/api/task/{a}/reminder-lead-time",
            Some(json!({ "reminderLeadTime": null })),
        ),
        step(
            "lead time ungültig",
            "PUT",
            "/api/task/{a}/reminder-lead-time",
            Some(json!({ "reminderLeadTime": "NIE" })),
        ),
        step("delete nicht archiviert", "DELETE", "/api/task/{c}", None),
        step(
            "archivieren",
            "PATCH",
            "/api/task/{c}",
            Some(json!({ "isArchived": true })),
        ),
        step("list archiviert", "GET", "/api/task?archived=true", None),
        step("list aktiv", "GET", "/api/task?archived=false", None),
        step(
            "complete archiviert",
            "PUT",
            &format!("/api/task/{{c}}/completions/{}", day(0)),
            None,
        ),
        step("delete archiviert", "DELETE", "/api/task/{c}", None),
        step("get gelöscht", "GET", "/api/task/{c}", None),
        step("delete all", "DELETE", "/api/task", None),
        step("list nach delete all", "GET", "/api/task", None),
    ]
}

// ---------------------------------------------------------------------------
// Backends
// ---------------------------------------------------------------------------

/// Eines der beiden Backends, wie der Test es anspricht.
enum Target {
    Rust { state: AppState, token: String },
    Spring { base: String, cookie: String },
}

impl Target {
    /// Schickt eine Anfrage und gibt Status und JSON-Body zurück.
    async fn call(&self, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
        match self {
            Target::Rust { state, token } => {
                let (status, body) = send(state, method, path, Some(token), body.cloned()).await;
                (status.as_u16(), body)
            }
            Target::Spring { base, cookie } => {
                let client = reqwest::Client::new();
                let mut request = client
                    .request(method.parse().unwrap(), format!("{base}{path}"))
                    // Spring prüft CSRF per Double-Submit: Cookie und Header gleich.
                    .header("cookie", format!("{cookie}; XSRF-TOKEN=compare"))
                    .header("x-xsrf-token", "compare");
                if let Some(body) = body {
                    request = request.json(body);
                }
                let response = request.send().await.expect("Spring antwortet nicht");
                let status = response.status().as_u16();
                let text = response.text().await.unwrap_or_default();
                (status, serde_json::from_str(&text).unwrap_or(Value::Null))
            }
        }
    }
}

/// Der gestartete Spring-Prozess. Wird beim Drop beendet.
struct SpringProcess(Child);

impl Drop for SpringProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Wurzel des Repos (ein Verzeichnis über `backend-rs/`).
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

/// Schlüssel für das selbst signierte Spring-Cookie. Genau 32 Zeichen, damit
/// Spring HS256 wählt (ab 64 Zeichen würde es HS512 erwarten).
const SPRING_JWT_SECRET: &str = "0123456789abcdef0123456789abcdef";
const EMAIL: &str = "compare@example.com";

/// Baut das Spring-Jar und startet es gegen die Datenbank `database`.
async fn start_spring(
    options: &PgConnectOptions,
    password: &str,
    database: &str,
) -> (SpringProcess, String) {
    let backend = repo_root().join("backend");
    let status = Command::new("./gradlew")
        .args(["bootJar", "-x", "test", "-q"])
        .current_dir(&backend)
        .status()
        .expect("./gradlew nicht startbar");
    assert!(status.success(), "Spring-Build fehlgeschlagen");

    let jar = backend.join("build/libs/recur-0.0.1-SNAPSHOT.jar");
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    // Die Ausgabe von Spring landet im Logfile, das hilft bei Startproblemen.
    let log = std::fs::File::create(std::env::temp_dir().join("recur-compare-spring.log")).unwrap();
    let child = Command::new("java")
        .args(["-jar", jar.to_str().unwrap()])
        .env(
            "DB_URL",
            format!(
                "jdbc:postgresql://{}:{}/{database}",
                options.get_host(),
                options.get_port()
            ),
        )
        .env("DB_USERNAME", options.get_username())
        .env("DB_PASSWORD", password)
        .env("JWT_SECRET", SPRING_JWT_SECRET)
        .env("SERVER_PORT", port.to_string())
        // Pflichtwerte ohne Default, im Test ohne Bedeutung.
        .env("GOOGLE_CLIENT_ID", "x")
        .env("GOOGLE_CLIENT_SECRET", "x")
        .env("GITHUB_CLIENT_ID", "x")
        .env("GITHUB_CLIENT_SECRET", "x")
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("java nicht startbar");
    let mut process = SpringProcess(child);

    let base = format!("http://127.0.0.1:{port}");
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        if let Some(status) = process.0.try_wait().unwrap() {
            panic!("Spring ist beendet: {status}");
        }
        // Eine Antwort (auch 401) heißt: der Server läuft.
        if reqwest::get(format!("{base}/api/task")).await.is_ok() {
            return (process, base);
        }
        assert!(Instant::now() < deadline, "Spring startet nicht in 180 s");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Legt den Spring-User direkt in der DB an und gibt das Auth-Cookie zurück.
async fn spring_login(connection: &mut PgConnection) -> String {
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO data.app_user (id, email, first_name, provider, enabled, email_verified, date_created) \
         VALUES ($1, $2, 'Compare', 'LOCAL', true, true, now())",
    )
    .bind(id)
    .bind(EMAIL)
    .execute(&mut *connection)
    .await
    .unwrap();

    let now = Utc::now().timestamp();
    let claims = json!({ "sub": EMAIL, "userId": id.to_string(), "iat": now, "exp": now + 3600 });
    let token = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(SPRING_JWT_SECRET.as_bytes()).unwrap(),
    )
    .unwrap();
    format!("access_token={token}")
}

// ---------------------------------------------------------------------------
// Normalisieren und vergleichen
// ---------------------------------------------------------------------------

/// Felder, deren Wert von der Erstellungszeit abhängt.
const VOLATILE_KEYS: &[&str] = &["dateCreated", "updatedAt", "timestamp"];

/// Nummeriert eine UUID in der Reihenfolge ihres ersten Auftretens.
fn id_placeholder(id: &str, ids: &mut HashMap<String, usize>) -> String {
    let next = ids.len() + 1;
    format!("<id {}>", *ids.entry(id.to_string()).or_insert(next))
}

/// Ersetzt UUIDs mitten in einem Text (z. B. in Fehlermeldungen).
fn replace_uuids(text: &str, ids: &mut HashMap<String, usize>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        match rest.get(..36).filter(|w| uuid::Uuid::parse_str(w).is_ok()) {
            Some(candidate) => {
                out.push_str(&id_placeholder(candidate, ids));
                rest = &rest[36..];
            }
            None => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// Macht die Antworten beider Backends vergleichbar.
///
/// * Task-Listen werden nach Name sortiert.
/// * UUIDs werden pro Backend in der Reihenfolge ihres Auftretens nummeriert.
/// * Zeitstempel werden auf Millisekunden und UTC vereinheitlicht, die
///   zeitabhängigen Felder ganz ersetzt.
/// * Zahlen werden als Fließkomma gerundet verglichen (`100` und `100.0`).
fn normalize(value: &Value, key: Option<&str>, ids: &mut HashMap<String, usize>) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), normalize(v, Some(k), ids)))
                .collect(),
        ),
        Value::Array(items) => {
            // Spring sortiert Task-Listen nicht, Rust nach Erstellung. Das
            // Frontend sortiert selbst, daher wird hier nach Name geordnet.
            let mut items = items.clone();
            items.sort_by_key(|item| item["name"].as_str().map(str::to_string));
            Value::Array(items.iter().map(|v| normalize(v, None, ids)).collect())
        }
        Value::Number(n) => json!((n.as_f64().unwrap() * 1e6).round() / 1e6),
        Value::String(s) => {
            if key.is_some_and(|k| VOLATILE_KEYS.contains(&k)) {
                return json!("<zeit>");
            }
            if uuid::Uuid::parse_str(s).is_ok() {
                return json!(id_placeholder(s, ids));
            }
            if s.len() > 36 {
                return json!(replace_uuids(s, ids));
            }
            if let Ok(time) = DateTime::parse_from_rfc3339(s) {
                return json!(
                    time.with_timezone(&Utc)
                        .to_rfc3339_opts(SecondsFormat::Millis, true)
                );
            }
            value.clone()
        }
        other => other.clone(),
    }
}

/// Sammelt alle Unterschiede als `(Pfad, Spring, Rust)`.
fn diff(path: &str, spring: &Value, rust: &Value, out: &mut Vec<(String, Value, Value)>) {
    match (spring, rust) {
        (Value::Object(a), Value::Object(b)) => {
            let mut keys: Vec<_> = a.keys().chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            for key in keys {
                let child = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                diff(
                    &child,
                    a.get(key).unwrap_or(&Value::Null),
                    b.get(key).unwrap_or(&Value::Null),
                    out,
                );
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                diff(&format!("{path}[{i}]"), x, y, out);
            }
        }
        _ if spring == rust => {}
        _ => out.push((path.to_string(), spring.clone(), rust.clone())),
    }
}

fn is_known(step: &str, path: &str) -> Option<&'static str> {
    KNOWN_DIFFS
        .iter()
        .find(|(s, p, _)| {
            let step_matches = match s.strip_suffix('*') {
                Some(prefix) => step.starts_with(prefix),
                None => *s == step,
            };
            step_matches && *p == path
        })
        .map(|(_, _, reason)| *reason)
}

/// Ersetzt `{a}` usw. im Pfad durch die gespeicherten IDs.
fn fill(path: &str, saved: &HashMap<&str, String>) -> String {
    saved.iter().fold(path.to_string(), |p, (name, id)| {
        p.replace(&format!("{{{name}}}"), id)
    })
}

/// Server-URL aus `DATABASE_URL` (ohne den `search_path`-Zusatz) samt Passwort.
fn server_options() -> (PgConnectOptions, String) {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL nicht gesetzt");
    let password = url::Url::parse(&url)
        .unwrap()
        .password()
        .unwrap_or_default()
        .to_string();
    (PgConnectOptions::from_str(&url).unwrap(), password)
}

#[sqlx::test(migrations = false)]
#[ignore = "braucht Java 25 und Gradle, siehe Moduldokumentation"]
async fn rust_matches_spring(test_pool: PgPool) {
    // Rust: migrierte Test-DB, Clerk-Mock, Aufruf direkt am Router.
    let pool = app_pool(&test_pool).await;
    db::migrate(&pool).await.unwrap();
    let clerk = MockClerk::start().await;
    clerk.add_user("user_compare", EMAIL, true, Some("Compare"));
    let rust = Target::Rust {
        token: clerk.token("user_compare"),
        state: clerk.app_state(pool),
    };

    // Spring: zweite DB, in der Spring sein Schema selbst anlegt.
    let (options, password) = server_options();
    let spring_db = format!("recur_compare_{}", uuid::Uuid::new_v4().simple());
    let mut admin = PgConnection::connect_with(&options).await.unwrap();
    // Der Name stammt aus einer UUID, nicht aus Eingaben.
    raw_sql(AssertSqlSafe(format!("CREATE DATABASE {spring_db}")))
        .execute(&mut admin)
        .await
        .unwrap();
    let mut spring_conn = options
        .clone()
        .database(&spring_db)
        .connect()
        .await
        .unwrap();
    raw_sql("CREATE SCHEMA IF NOT EXISTS data")
        .execute(&mut spring_conn)
        .await
        .unwrap();
    let (process, base) = start_spring(&options, &password, &spring_db).await;
    let cookie = spring_login(&mut spring_conn).await;
    let spring = Target::Spring { base, cookie };

    // Szenario gegen beide Backends.
    let mut saved: [HashMap<&str, String>; 2] = Default::default();
    let mut ids: [HashMap<String, usize>; 2] = Default::default();
    let mut unknown = Vec::new();
    let mut known = Vec::new();
    for step in scenario() {
        let mut results = Vec::new();
        for (i, target) in [&spring, &rust].into_iter().enumerate() {
            let path = fill(&step.path, &saved[i]);
            let (status, body) = target.call(step.method, &path, step.body.as_ref()).await;
            if let (Some(name), true) = (step.save_as, status < 300) {
                saved[i].insert(name, body["id"].as_str().unwrap().to_string());
            }
            results.push((status, normalize(&body, None, &mut ids[i])));
        }
        let mut found = Vec::new();
        if results[0].0 != results[1].0 {
            found.push((
                "$status".to_string(),
                json!(results[0].0),
                json!(results[1].0),
            ));
        }
        diff("", &results[0].1, &results[1].1, &mut found);
        for (path, s, r) in found {
            let path = if path.is_empty() {
                "$body".to_string()
            } else {
                path
            };
            let line = format!(
                "[{}] {} {}: Spring={s} Rust={r}",
                step.name, step.method, path
            );
            match is_known(step.name, &path) {
                Some(reason) => known.push(format!("{line} ({reason})")),
                None => unknown.push(line),
            }
        }
    }

    // Aufräumen, bevor die Ergebnisse geprüft werden.
    drop(process);
    drop(spring_conn);
    raw_sql(AssertSqlSafe(format!(
        "DROP DATABASE {spring_db} WITH (FORCE)"
    )))
    .execute(&mut admin)
    .await
    .unwrap();

    println!("\nBekannte Unterschiede ({}):", known.len());
    known.iter().for_each(|line| println!("  {line}"));
    println!("\nUnerwartete Unterschiede ({}):", unknown.len());
    unknown.iter().for_each(|line| println!("  {line}"));
    assert!(unknown.is_empty(), "Rust weicht von Spring ab");
}
