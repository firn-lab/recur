# backend-rs

Rust-Neuschreibung des Recur-Backends mit [Axum](https://docs.rs/axum) (Issue #296). Das Spring-Backend in `backend/` bleibt bis zum Cutover (Etappe 8) bestehen.

Stand: **Etappe 1 (Grundgerüst)**. Es gibt nur `GET /api/health`.

## Aufbau

| Datei | Aufgabe |
| --- | --- |
| `src/main.rs` | Startpunkt: Env lesen, Logging einrichten, Server starten, sauber beenden |
| `src/lib.rs` | `app()` baut den Router, hier kommen alle Routen und Handler hin |
| `tests/health.rs` | Integrationstest, ruft den Router ohne Server auf |
| `Dockerfile` | Mehrstufiger Build (`rust:1-slim` → `debian:bookworm-slim`) |

Einstieg in die Rust-Konzepte: [`docs/rust-einstieg.md`](../docs/rust-einstieg.md).

## Start

Voraussetzung: Rust (`rustup`, aktuelle stable-Version).

```sh
cargo run                  # Server auf http://localhost:8080
curl localhost:8080/api/health   # {"status":"UP"}
```

## Tests und Prüfungen

Das macht auch die CI (`.github/workflows/backend-rs.yml`):

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --open   # Doku ansehen
cargo test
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
| `PORT` | `8080` | Port des Servers |
| `RUST_LOG` | `info` | Log-Level, z. B. `debug` oder `recur_backend=debug,tower_http=debug` |

Lokal wird eine `.env` im Ordner `backend-rs/` gelesen (nicht committen).
