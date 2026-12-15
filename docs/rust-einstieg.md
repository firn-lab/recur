# Rust-Einstieg anhand von `backend-rs`

Kurze Erklärung der Konzepte, die im Code von `backend-rs/` vorkommen. Wächst mit jeder Etappe von #296.

## Ownership und Borrowing

Jeder Wert hat genau einen Besitzer. Wird der Wert weitergegeben (`let b = a;`), gehört er `b`, `a` ist danach ungültig. Statt zu verschieben kann man ausleihen: `&a` (lesen) oder `&mut a` (ändern, nur einer gleichzeitig). So braucht Rust keinen Garbage Collector und verhindert trotzdem Zugriffe auf freigegebenen Speicher.

Im Code: In `main.rs` wird `value` aus `env::var("PORT")` per Referenz im Fehlertext benutzt (`{value}`) und danach nochmals geparst, ohne dass es verschoben wird.

## `Result` und `?`

Funktionen, die scheitern können, geben `Result<Ok, Fehler>` zurück statt Exceptions zu werfen. Der Operator `?` bedeutet: bei `Err` sofort aus der Funktion zurückkehren, bei `Ok` den Wert auspacken.

Im Code: `TcpListener::bind(...).await?` in `main.rs`. Der Rückgabetyp `Box<dyn std::error::Error>` nimmt jeden Fehlertyp auf.

## Traits

Ein Trait beschreibt Verhalten, ähnlich einem Java-Interface. Axum nutzt `IntoResponse`: Alles, was dieses Trait implementiert, darf ein Handler zurückgeben.

Im Code: `health()` in `lib.rs` gibt `Json<Value>` zurück, das `IntoResponse` implementiert.

## `async` und Tokio

`async fn` gibt einen `Future` zurück, der erst läuft, wenn man ihn mit `.await` abwartet. Eine Laufzeit (hier Tokio) führt viele Futures auf wenigen Threads aus. `#[tokio::main]` startet diese Laufzeit für `main`.

Im Code: alle Handler und `main` sind `async`; `tokio::select!` in `shutdown_signal` wartet auf das erste von mehreren Ereignissen.

## Axum: Router, Handler, Extractors

- `Router::new().route("/pfad", get(handler))` ordnet Pfad und HTTP-Methode einem Handler zu (Spring: `@GetMapping`).
- Ein Handler ist eine `async fn`. Seine Parameter heissen **Extractors**: Axum füllt sie aus der Anfrage (`Path<T>`, `Query<T>`, `Json<T>`, später auch ein eigener `CurrentUser`). Spring: `@PathVariable`, `@RequestBody`.
- `.layer(...)` hängt Middleware an (Spring: Filter). Hier der `TraceLayer` für Request-Logs.

Im Code: `app()` in `lib.rs`.

## Tests ohne Server

`router.oneshot(request)` (aus `tower::ServiceExt`) ruft den Router direkt auf und liefert die Antwort. Kein Port, kein HTTP, schnell.

Im Code: `tests/health.rs`.

## sqlx: Pool, `query!` und Migrationen (Etappe 2)

- **`PgPool`** ist eine Menge wiederverwendbarer DB-Verbindungen (Spring: HikariCP). Er ist billig zu klonen (`Clone` kopiert nur einen Zeiger) und darf deshalb von vielen Handlern gleichzeitig benutzt werden.
- **Axum-State:** `Router::with_state(pool)` hinterlegt den Pool, ein Handler holt ihn mit dem Extractor `State<PgPool>` (Spring: `@Autowired`).
- **`sqlx::query!`** ist ein Makro: Beim Kompilieren verbindet es sich mit der DB (`DATABASE_URL`) und prüft SQL, Spaltennamen und Typen. Ein Tippfehler im SQL ist ein Compile-Fehler, kein Laufzeitfehler. Damit CI und Docker ohne DB bauen, speichert `cargo sqlx prepare` die Ergebnisse in `.sqlx/` (`SQLX_OFFLINE=true`).
- **Migrationen:** SQL-Dateien in `migrations/`, nummeriert. `sqlx::migrate!()` bettet sie beim Kompilieren ins Binary ein, `.run(&pool)` wendet die noch fehlenden an und merkt sich das in der Tabelle `_sqlx_migrations`. Eine bereits angewendete Datei darf nie geändert werden (Prüfsumme), Änderungen sind immer eine neue Datei.
- **`#[sqlx::test]`** legt für jeden Test eine frische DB an und löscht sie danach wieder. Der Test bekommt dafür den Pool als Parameter.

Im Code: `src/db.rs`, `health()` in `src/lib.rs`, `tests/migrations.rs`.

## Eigene Extractors, `Arc` und `RwLock` (Etappe 3)

- **Eigener Extractor:** Ein Typ, der `FromRequestParts` implementiert, darf als Handler-Parameter stehen. Axum ruft `from_request_parts` vor dem Handler auf. Schlägt es fehl (`Err(AppError)`), läuft der Handler gar nicht und der Client bekommt direkt die Fehlerantwort. Genau so schützt `AuthUser` die Routen (Spring: Security-Filter).
- **`Arc<T>`** ist ein Zeiger mit Referenzzähler, den mehrere Besitzer teilen (auch über Threads hinweg). `AppState` hält den `Authenticator` in einem `Arc`, ein Klon des Zustands kopiert nur den Zeiger.
- **`RwLock`** erlaubt viele gleichzeitige Leser oder einen einzelnen Schreiber. Der JWKS-Cache wird bei jedem Request gelesen und nur selten neu geschrieben. Die `tokio`-Variante kann man über `.await` hinweg halten.
- **`Option` und `Result` verketten:** `.ok_or(...)`, `.map_err(...)`, `.filter(...)` formen den einen in den anderen Typ um, ohne `match`. Mit `?` am Ende steigt die Funktion bei `Err` aus.
- **Closures:** `Config::from_lookup(|name| ...)` bekommt eine Funktion als Argument. Im Betrieb liest sie die Umgebung, im Test ein festes Beispiel.

Im Code: `src/auth.rs`, `src/config.rs`, `tests/common/mod.rs` (Mock-Server mit demselben Axum).

## Enums, serde, Transaktionen und Tests mit Daten (Etappe 4)

- **`enum` mit Daten- und Text-Abbildung:** `Frequency`, `Category` und `ReminderLeadTime` sind Enums. `#[derive(Serialize, Deserialize)]` mit `#[serde(rename_all = "SCREAMING_SNAKE_CASE")]` macht aus `Frequency::Weekly` den Text `"WEEKLY"` und umgekehrt (Spring: `@Enumerated(STRING)`). Ein unbekannter Wert ergibt beim Einlesen einen Fehler, den `AppJson` als 400 beantwortet.
- **`Option<T>` statt `null`:** Ein Feld, das fehlen darf, ist `Option<T>`. Der Compiler zwingt dich, `None` zu behandeln (`match`, `if let`, `?`, `unwrap_or`). So gibt es keine `NullPointerException`. In `PatchTask` bedeutet `None` «nicht ändern».
- **Trait `From`:** `impl From<TaskRow> for TaskResponse` erlaubt `row.into()`. Die Umwandlung von der DB-Zeile in die Antwort (inkl. Fortschrittsberechnung) liegt so an einer Stelle.
- **Reine Funktionen testen:** `progress.rs` hat keine DB und kein `async`, nur Eingaben und Rückgabewerte. Darum sind die Tests (`#[cfg(test)] mod tests`) direkt in derselben Datei und laufen in Millisekunden.
- **Transaktionen:** `let mut tx = pool.begin().await?;` startet eine, `tx.commit().await?` schliesst sie ab. Wird `tx` vorher verworfen (etwa durch ein `?` bei einem Fehler), macht sqlx automatisch ein Rollback. `SELECT ... FOR UPDATE` sperrt die Task-Zeile, damit zwei gleichzeitige Haken die Intervall-Regel nicht umgehen.
- **`query_as!` mit Overrides:** Ein `"name!: Typ"` im SQL sagt dem Makro, dass die Spalte nie `NULL` ist und welcher Rust-Typ passt. `"name?"` erzwingt `Option`.
- **Integrationstest mit echten Requests:** `tests/tasks.rs` ruft den Router per `oneshot` auf, mit Token aus dem Mock-Clerk und einer frischen DB pro Test (`#[sqlx::test]`). Es läuft also der ganze Weg Extractor → Handler → SQL → JSON.

Im Code: `src/tasks/`, `src/extract.rs`, `tests/tasks.rs`.

## Gemeinsame Fehlersammler, `ON CONFLICT`, Katalog-Migration (Etappe 5)

- **Ein Typ für Validierungsfehler:** `FieldErrors` (in `error.rs`) sammelt Meldungen pro Feld und gibt sie mit `finish()` als einen 400er zurück. Task- und Profil-Validierung nutzen denselben Code. Ein `BTreeMap` hält die Felder sortiert, die Meldung ist damit immer gleich.
- **Zwei Schritte über Systemgrenzen:** `delete_me` ist erst eine Transaktion (alles oder nichts), dann ein HTTP-Aufruf an Clerk. Beides lässt sich nicht atomar machen. Deshalb ist die Reihenfolge bewusst gewählt: Scheitert nur der zweite Schritt, ist ein erneuter Versuch sicher.
- **`INSERT ... ON CONFLICT DO NOTHING`** legt die Notification-Settings beim ersten Zugriff an, auch wenn zwei Requests gleichzeitig kommen. Danach liest ein normales `SELECT` die Zeile.
- **`COALESCE($2, spalte)`** macht ein partielles Update in einem Statement: Ein `NULL`-Parameter lässt die Spalte unverändert (dazu passt `Option<T>` = `None`).
- **Migration aus dem Katalog:** `0004` liest in einem `DO`-Block alle Fremdschlüssel auf `app_user` aus `pg_constraint` und stellt sie um. So deckt sie auch Alt-Tabellen ab, die dieses Repository nicht kennt.

Im Code: `src/users.rs`, `src/notification_settings.rs`, `migrations/0004_user_delete_cascade.sql`, `tests/account.rs`.

## Hintergrund-Tasks, Locks und Traits importieren (Etappe 6)

- **`tokio::spawn`** startet einen Task, der parallel zum Server läuft (Spring: `@Scheduled`). `tokio::time::interval_at` tickt in festem Abstand; `MissedTickBehavior::Skip` lässt verpasste Läufe ausfallen, statt sie nachzuholen. Der Task läuft in einer Endlosschleife und bricht nie mit einem Fehler ab, er loggt ihn nur.
- **Advisory-Lock** (`pg_try_advisory_lock`) ist eine von Postgres verwaltete Sperre mit frei wählbarer Nummer, gebunden an die Verbindung. Wer sie nicht bekommt, überspringt den Lauf. So arbeitet bei mehreren Instanzen nur eine. Der Lock muss auf **derselben** Verbindung wieder freigegeben werden, deshalb hält `run_once` eine Verbindung (`pool.acquire()`) für die ganze Dauer.
- **Uhr als Parameter:** `run_once(state, now)` bekommt die Zeit übergeben, statt `Utc::now()` selbst zu rufen. Dadurch lassen sich die Tests über Tage hinweg «vorspulen», ohne zu warten.
- **Trait muss im Scope sein:** `key_pair.public_key()` kompiliert erst mit `use ...::ECDSAP256PublicKeyLike`. Methoden aus einem Trait sind nur sichtbar, wenn man das Trait importiert hat. Fehlt der Import, meldet der Compiler «method not found» (und nennt das Trait meistens).
- **Fehler als `Option`/`Result` statt Exceptions für Konfiguration:** `PushService::new` gibt `Result<Self, String>` zurück. `main` bricht mit `?` ab, wenn die Schlüssel nicht passen. So scheitert ein falsch konfiguriertes Deployment sofort und laut.
- **Mock-Server im Test:** `MockPush` ist ein kleiner Axum-Server auf einem freien Port, der Anfragen aufzeichnet. Der Test entschlüsselt die empfangene Nachricht mit dem privaten Schlüssel des «Geräts» und prüft den Inhalt, also den ganzen Weg bis zum Browser.

Im Code: `src/push.rs`, `src/reminders.rs`, `src/subscriptions.rs`, `tests/push.rs`.


## Vergleichstest gegen ein zweites Backend (Etappe 7, entfernt in Etappe 8)

Der Test `tests/compare.rs` (PR #307, Git-Historie) verglich Rust mit dem alten Spring-Backend. Die Ergebnisse stehen im `backend-rs/README.md`. Er zeigte einige Rust-Muster, die auch anderswo nützlich sind:

- **`#[ignore]`** nimmt einen Test aus dem normalen `cargo test` heraus. Er läuft nur mit `cargo test -- --ignored`. Sinnvoll für Tests, die langsam sind oder externe Werkzeuge brauchen.
- **Prozess starten:** `std::process::Command` startet ein Programm als Kindprozess. `Child` wird in einem Struct mit `Drop` verpackt, das den Prozess beendet. So bleibt auch nach einem fehlgeschlagenen Test nichts im Hintergrund.
- **Zwei Varianten, eine Schnittstelle:** Ein `enum` mit zwei Varianten und einer Methode, in der `match` den Aufruf verteilt. Das ist die übliche Art in Rust, zwei Fälle zu vereinen, ohne ein Trait einzuführen.
- **JSON normalisieren:** `serde_json::Value` lässt sich rekursiv durchlaufen. IDs und Zeitstempel unterscheiden sich in jedem Lauf und werden durch Platzhalter ersetzt, bevor verglichen wird.
- **Dynamisches SQL:** sqlx 0.9 lehnt `format!`-Strings ab. `AssertSqlSafe(...)` sagt dem Compiler, dass man den Text selbst geprüft hat.
