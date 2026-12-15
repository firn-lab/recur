# backend-rs

Rust-Neuschreibung des Recur-Backends mit [Axum](https://docs.rs/axum) (Issue #296). Das Spring-Backend in `backend/` bleibt bis zum Cutover (Etappe 8) bestehen.

Stand: **Etappe 3 (Auth)**. Endpunkte: `GET /api/health` (prüft auch die DB) und `GET /api/auth/me` (geschützt, Clerk-Token).

## Aufbau

| Datei | Aufgabe |
| --- | --- |
| `src/main.rs` | Startpunkt: Env lesen, Logging einrichten, Server starten, sauber beenden |
| `src/lib.rs` | `app(pool)` baut den Router, hier kommen alle Routen und Handler hin |
| `src/db.rs` | DB-Pool (`search_path=data`) und `migrate()` |
| `src/config.rs` | Konfiguration aus Env (`Config::from_env`) |
| `src/auth.rs` | Token-Prüfung (JWKS, Claims) und der Extractor `AuthUser` |
| `src/clerk.rs` | Clerk Backend API (User-Daten beim ersten Login) |
| `src/users.rs` | `app_user`: suchen, per E-Mail verknüpfen, anlegen; `GET /api/auth/me` |
| `src/error.rs` | `AppError` → einheitliche JSON-Fehlerantwort |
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
- Neue Migration: `cargo sqlx migrate add <name>`, danach `cargo sqlx prepare -- --all-targets` und das geänderte `.sqlx/` mit einchecken. Ohne `.sqlx/` bricht der Docker-Build ab (`SQLX_OFFLINE=true`).
- `sqlx-cli` einmalig installieren: `cargo install sqlx-cli --no-default-features --features postgres,rustls`.
- Der Pool hat keine TLS-Unterstützung (interne DB im Docker-Netz).

## Tests und Prüfungen

Das macht auch die CI (`.github/workflows/backend-rs.yml`):

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --open   # Doku ansehen
cargo test                 # braucht DATABASE_URL, legt pro Test eine eigene Test-DB an
cargo sqlx prepare --check -- --all-targets
```

`#![warn(missing_docs)]` ist aktiv: Jedes öffentliche Item braucht einen Doc-Comment (`///`, Module `//!`).

## Docker

```sh
docker build -t recur-backend-rs backend-rs
docker run --rm -p 8080:8080 recur-backend-rs
```

## Env-Variablen

| Variable | Default | Bedeutung |
| --- | --- | --- |
| `DATABASE_URL` | – (Pflicht) | `postgres://user:pass@host:5432/recur`. Für `query!`/`sqlx`-CLI zusätzlich `?options=-csearch_path%3Ddata` anhängen |
| `CLERK_ISSUER` | – (Pflicht) | Frontend-API-URL der Clerk-Instanz (`iss` der Tokens). Das JWKS wird von `<issuer>/.well-known/jwks.json` geladen |
| `CLERK_AUTHORIZED_PARTIES` | – (Pflicht) | Erlaubte Frontend-Origins (`azp`), kommagetrennt |
| `CLERK_SECRET_KEY` | – (Pflicht) | Secret-Key für die Clerk Backend API (nie committen) |
| `PORT` | `8080` | Port des Servers |
| `RUST_LOG` | `info` | Log-Level, z. B. `debug` oder `recur_backend=debug,tower_http=debug` |

## Auth (Clerk)

Alle geschützten Routen erwarten `Authorization: Bearer <Clerk-Session-Token>`. Es gibt keine Cookies und kein CSRF. Ein Handler wird geschützt, indem er `AuthUser(user): AuthUser` als Parameter nimmt (siehe `users::me`). Beim ersten Login holt das Backend die Profildaten von Clerk: Eine bestehende Zeile mit gleicher, verifizierter E-Mail (`email_verified = true`) bekommt die `clerk_user_id`, sonst wird ein neuer User angelegt.

Lokal wird eine `.env` im Ordner `backend-rs/` gelesen (nicht committen).
