#!/usr/bin/env bash
# Erzeugt den `.sqlx/`-Cache für die `query!`-Makros neu.
#
# Läuft gegen eine FRISCHE Wegwerf-Datenbank, in der nur die Rust-Migrationen
# angewendet sind, genau wie in CI (`cargo sqlx prepare --check`) und im
# Docker-Build. Gegen die lokale Entwicklungs-DB (Hibernate-Schema mit Altlasten)
# kann der Cache in kleinen Details abweichen, und CI schlägt dann fehl.
#
# Voraussetzungen: Docker, `cargo install sqlx-cli --no-default-features --features postgres,rustls`.
set -euo pipefail
cd "$(dirname "$0")/.."

NAME=recur-sqlx-prepare
PORT=5499
docker rm -f "$NAME" >/dev/null 2>&1 || true
docker run -d --rm --name "$NAME" -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=recur \
  -p "$PORT:5432" postgres:16-alpine >/dev/null
trap 'docker rm -f "$NAME" >/dev/null 2>&1 || true' EXIT

until docker exec "$NAME" pg_isready -U postgres >/dev/null 2>&1; do sleep 1; done
sleep 2

export DATABASE_URL="postgres://postgres:postgres@localhost:$PORT/recur?options=-csearch_path%3Ddata"
docker exec "$NAME" psql -U postgres -d recur -c "CREATE SCHEMA IF NOT EXISTS data" >/dev/null
cargo sqlx migrate run
cargo sqlx prepare -- --all-targets
echo "Fertig: .sqlx/ ist aktuell. Geänderte Dateien mit einchecken."
