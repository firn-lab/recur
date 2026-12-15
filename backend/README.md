# backend

Rust-Neuschreibung des Recur-Backends mit [Axum](https://docs.rs/axum) (Issue #296). Es ersetzt das frühere Spring-Backend. Der Ordner hieß bis zum Cutover `backend-rs/`, das Spring-Backend lag in `backend/` (entfernt, die Historie liegt in Git).

Endpunkte: `GET /api/health`, `/api/auth/me` (inkl. Notification-Settings), `/api/task`, `/api/push` (siehe unten). Alles ausser `health` braucht ein Clerk-Token. Dazu läuft der Erinnerungs-Scheduler im Hintergrund.

## Aufbau

| Datei | Aufgabe |
| --- | --- |
| `src/main.rs` | Startpunkt: Env lesen, Logging einrichten, Server starten, sauber beenden |
| `src/lib.rs` | `app(pool)` baut den Router, hier kommen alle Routen und Handler hin |
| `src/db.rs` | DB-Pool (`search_path=data`) und `migrate()` |
| `src/config.rs` | Konfiguration aus Env (`Config::from_env`) |
| `src/auth.rs` | Token-Prüfung (JWKS, Claims) und der Extractor `AuthUser` |
| `src/clerk.rs` | Clerk Backend API (User-Daten beim ersten Login) |
| `src/users.rs` | `app_user`: suchen, per E-Mail verknüpfen, anlegen; `GET`/`PATCH`/`DELETE /api/auth/me` |
| `src/notification_settings.rs` | `GET`/`PATCH /api/auth/me/notification-settings` |
| `src/push.rs` | Push-Versand (Verschlüsselung, VAPID, Endpoint-Allowlist) |
| `src/subscriptions.rs` | `GET /api/push/vapid-public-key`, `POST`/`DELETE /api/push/subscriptions` |
| `src/reminders.rs` | Scheduler: Erinnerung und «Überfällig» per Push |
| `src/error.rs` | `AppError` → einheitliche JSON-Fehlerantwort |
| `src/extract.rs` | `AppJson`/`AppPath`/`AppQuery`: Axum-Extractors, deren Fehler als `AppError` kommen |
| `src/tasks/` | Task-Endpunkte: `mod.rs` (Handler), `model.rs` (Typen, Validierung), `progress.rs` (Fortschritt, reine Funktionen), `queries.rs` (SQL) |
| `migrations/` | SQL-Migrationen (sqlx), laufen beim Start |
| `.sqlx/` | Cache für die `query!`-Makros, einchecken |
| `tests/` | Integrationstests (brauchen Postgres). `common/` = Mock-Clerk, `fixtures/` = Legacy-Schema und Test-Schlüssel (nur für Tests) |
| `Dockerfile` | Mehrstufiger Build (`rust:1-slim` → `debian:bookworm-slim`) |

Einstieg in die Rust-Konzepte: [`docs/rust-einstieg.md`](../docs/rust-einstieg.md).

## Start

Voraussetzungen: Rust (`rustup`, aktuelle stable-Version) und eine laufende Postgres-DB (`docker compose up -d db` im Repo-Root, Port 5436).

```sh
cp .env.example .env       # DATABASE_URL und CLERK_* eintragen
cargo run                  # Server auf http://localhost:8080, migriert die DB beim Start
curl localhost:8080/api/health   # {"status":"UP"}
```

`.env` wird auch von den `query!`-Makros beim Kompilieren gelesen.

## Datenbank und Migrationen

- Alle Tabellen liegen im Schema `data`. Jede Verbindung setzt `search_path=data`, im SQL steht kein `data.`-Präfix.
- `migrations/0001_baseline.sql` ist idempotent: Sie legt auf einer leeren DB alles an und lässt die bestehende (von Hibernate erzeugte) Prod-DB unberührt. Altlasten des Spring-Backends werden nicht angefasst.
- Neue Migration: `cargo sqlx migrate add <name>`. Cargo bemerkt neue Dateien in `migrations/` nicht von selbst: danach `touch src/db.rs`, sonst läuft der alte Stand (`sqlx::migrate!` bettet sie beim Kompilieren ein). Nach jeder Änderung an einer `query!`-Abfrage oder Migration `scripts/prepare-sqlx.sh` ausführen und das geänderte `.sqlx/` mit einchecken. Das Skript nutzt eine frische Wegwerf-DB (Docker) nur mit den Rust-Migrationen, wie CI. Gegen die lokale Entwicklungs-DB (Hibernate-Schema) kann der Cache abweichen und CI scheitert dann an `prepare --check`. Ohne `.sqlx/` bricht der Docker-Build ab (`SQLX_OFFLINE=true`).
- `sqlx-cli` einmalig installieren: `cargo install sqlx-cli --no-default-features --features postgres,rustls`.
- Der Pool hat keine TLS-Unterstützung (interne DB im Docker-Netz).

## Tests und Prüfungen

Das macht auch die CI (`.github/workflows/backend.yml`):

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --open   # Doku ansehen
cargo test                 # braucht DATABASE_URL, legt pro Test eine eigene Test-DB an
cargo sqlx prepare --check -- --all-targets
```

### Vergleich mit Spring

Vor dem Cutover lief ein Vergleichstest (`tests/compare.rs`, inzwischen mit dem Spring-Backend entfernt, abrufbar in der Git-Historie, PR #307). Er schickte dasselbe Szenario an Spring und Rust und verglich die normalisierten Antworten. Die bekannten Unterschiede:

- Fehlerantworten: `error` hat bei Spring eigene Kurztexte, bei Rust den HTTP-Statustext, `path` fehlt bei Rust, einzelne Meldungen waren bei Spring englisch. Das Frontend liest nur `message`.
- Beim Anlegen und nach `PATCH` lieferte Spring `amountDid` und `daysInSpan` als `null`, Rust liefert die berechneten Werte.
- Die Task-Liste ist bei Rust nach Erstellung absteigend sortiert, Spring sortierte nicht. Das Frontend sortiert selbst.
- `DELETE /api/task` (alle löschen) lieferte bei Spring 500 (`deleteByOwner` ohne Transaktion), Rust löscht alle Tasks.
- Löschen eines nicht archivierten Tasks: Spring 403 ohne Body, Rust 403 mit JSON-Fehlertext.

`#![warn(missing_docs)]` ist aktiv: Jedes öffentliche Item braucht einen Doc-Comment (`///`, Module `//!`).

## Docker

```sh
docker build -t recur-backend backend
docker run --rm -p 8080:8080 recur-backend
```

Die CI baut das Image bei jeder Änderung (ohne Push), damit ein kaputtes Dockerfile früh auffällt.

## Env-Variablen

| Variable | Default | Bedeutung |
| --- | --- | --- |
| `DATABASE_URL` | – (Pflicht) | `postgres://user:pass@host:5432/recur`. Für `query!`/`sqlx`-CLI zusätzlich `?options=-csearch_path%3Ddata` anhängen |
| `CLERK_ISSUER` | – (Pflicht) | Frontend-API-URL der Clerk-Instanz (`iss` der Tokens). Das JWKS wird von `<issuer>/.well-known/jwks.json` geladen |
| `CLERK_AUTHORIZED_PARTIES` | – (Pflicht) | Erlaubte Frontend-Origins (`azp`), kommagetrennt |
| `CLERK_SECRET_KEY` | – (Pflicht) | Secret-Key für die Clerk Backend API (nie committen) |
| `VAPID_PUBLIC_KEY` / `VAPID_PRIVATE_KEY` | leer = Push aus | VAPID-Schlüsselpaar (base64url). Beide oder keiner |
| `VAPID_SUBJECT` | `mailto:noreply@recur.app` | Kontakt für den Push-Dienst |
| `PORT` | `8080` | Port des Servers |
| `RUST_LOG` | `info` | Log-Level, z. B. `debug` oder `recur_backend=debug,tower_http=debug` |

## Tasks (`/api/task`)

Nur eigene, persönliche Tasks. Gruppen/Projekte (Phase 2) gibt es nicht, die Gruppenfelder der Antwort (`project`, `completedBy`, `assignedMembers`, `archivedBy`) sind immer `null` bzw. `[]`.

| Methode und Pfad | Zweck |
| --- | --- |
| `GET /api/task` | Alle eigenen Tasks, neueste zuerst. `?archived=true` nur archivierte (hat Vorrang), `?favorite=true` nur Favoriten |
| `GET /api/task/{id}` | Ein Task |
| `POST /api/task` | Anlegen (strikt validiert), Antwort 201 |
| `PATCH /api/task/{id}` | Partielles Update (`null` = nicht ändern). Query: `favorite`, `archived`, `resetProgress=true` (alle Haken löschen) |
| `DELETE /api/task/{id}` | Nur archivierte Tasks (sonst 403) |
| `DELETE /api/task` | Alle eigenen Tasks |
| `PUT` / `DELETE /api/task/{id}/completions/{YYYY-MM-DD}` | Tag abhaken / Haken entfernen |
| `PUT /api/task/{id}/reminder-lead-time` | Erinnerungs-Vorlauf für diesen Task (`null` = Kontoeinstellung) |

**Fortschritt** wird nie gespeichert, sondern bei jeder Antwort aus `task_completion` berechnet (`amountDid`, `progress`, `daysInSpan`, `lastAmountDidAt`). `progress = amountDid / (daysInSpan / Intervall) × 100` mit Intervallen 1/7/30/365 Tage, `ONCE` ist 0 oder 100, nicht auf 100 begrenzt. Regeln beim Abhaken: nicht in der Zukunft (UTC), nicht vor der Erstellung, höchstens ein Haken pro Intervall (bei `ONCE` insgesamt einer), archivierte Tasks sind schreibgeschützt.

## Konto und Settings (`/api/auth/me`)

| Methode und Pfad | Zweck |
| --- | --- |
| `GET /api/auth/me` | Der angemeldete User (`id`, `email`, `firstName`, `lastName`, `avatarUrl`) |
| `PATCH /api/auth/me` | Ersetzt Vorname (Pflicht), Nachname und Avatar-URL (`http(s)`, leer löscht). Die E-Mail ändert sich nie |
| `DELETE /api/auth/me` | Löscht das Konto samt aller Daten (204), danach den Clerk-User |
| `GET` / `PATCH /api/auth/me/notification-settings` | `emailEnabled` (ohne Wirkung), `pushEnabled`, `reminderLeadTime`. `PATCH` ist partiell, die Zeile entsteht beim ersten Zugriff mit Standardwerten |

**Konto löschen:** Erst eine DB-Transaktion (Tasks samt Kindzeilen, dann `DELETE FROM app_user`, den Rest räumen die Fremdschlüssel aus Migration `0004` auf), danach `DELETE /v1/users/{id}` bei Clerk. Scheitert Clerk, antwortet das Backend 503, die Daten sind aber schon gelöscht. Ein erneuter Versuch klappt: Das Token gilt noch, der User wird leer neu angelegt und samt Clerk-User gelöscht.

## Web-Push und Erinnerungen

| Methode und Pfad | Zweck |
| --- | --- |
| `GET /api/push/vapid-public-key` | `{"publicKey": "..."}` für `pushManager.subscribe` (`""`, wenn Push nicht konfiguriert ist) |
| `POST /api/push/subscriptions` | Gerät anmelden (201), Body wie `PushSubscription.toJSON()`. Idempotent, ein anderer User mit demselben Browser übernimmt die Subscription |
| `DELETE /api/push/subscriptions?endpoint=…` | Gerät abmelden (204), nur eigene |

- **Endpoint-Allowlist (SSRF-Schutz):** Das Backend sendet HTTP-Requests an die vom Browser gemeldete URL. Deshalb sind nur `https` und bekannte Push-Dienste erlaubt (FCM, Mozilla, Apple, Windows, siehe `src/push.rs`). Neuer Dienst: Konstante dort ergänzen. Weiterleitungen werden nicht gefolgt.
- **Scheduler:** Ein `tokio`-Task prüft eine Minute nach dem Start und danach alle 15 Minuten die Tasks (nicht archiviert, mit Fälligkeit, aktives Konto). Erinnerung ab `Fälligkeit − Vorlauf` (Task-Override, sonst Kontoeinstellung, sonst 24 h), «Überfällig» 1 Stunde (mit Startzeit) bzw. 1 Tag (ohne) nach der Fälligkeit. Pro Task, User und Typ höchstens eine Nachricht (`notification_log`). Bei ausgeschaltetem Push wird nur eingetragen, nicht gesendet. Ein Postgres-Advisory-Lock sorgt dafür, dass bei mehreren Instanzen nur eine arbeitet.
- **Ohne VAPID-Keys** sind Push und Scheduler aus (es werden keine Erinnerungen als gesendet eingetragen). Sind sie gesetzt, aber ungültig oder passen nicht zusammen, startet das Backend nicht.
- **Keys erzeugen** (Node): `node -e 'const c=require("crypto").createECDH("prime256v1");c.generateKeys();const b=x=>x.toString("base64url");console.log("VAPID_PUBLIC_KEY="+b(c.getPublicKey()));console.log("VAPID_PRIVATE_KEY="+b(c.getPrivateKey()))'`. Pro Umgebung ein eigenes Paar, den privaten Schlüssel nie committen.

## Auth (Clerk)

Alle geschützten Routen erwarten `Authorization: Bearer <Clerk-Session-Token>`. Es gibt keine Cookies und kein CSRF. Ein Handler wird geschützt, indem er `AuthUser(user): AuthUser` als Parameter nimmt (siehe `users::me`). Beim ersten Login holt das Backend die Profildaten von Clerk: Eine bestehende Zeile mit gleicher, verifizierter E-Mail (`email_verified = true`) bekommt die `clerk_user_id`, sonst wird ein neuer User angelegt.

Lokal wird eine `.env` im Ordner `backend/` gelesen (nicht committen).
