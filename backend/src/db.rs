//! Datenbank-Anbindung: Pool aufbauen und Migrationen ausführen.
//!
//! Alle Tabellen liegen im Schema `data`. Statt in jedem SQL `data.` zu
//! schreiben, setzt jede Verbindung des Pools `search_path=data`.

use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

/// Maximale Anzahl gleichzeitiger DB-Verbindungen.
const MAX_CONNECTIONS: u32 = 5;

/// Baut den Verbindungspool aus einer `postgres://`-URL.
///
/// # Example
///
/// ```no_run
/// # async fn demo() -> Result<(), sqlx::Error> {
/// let pool = ritmo_backend::db::connect("postgres://postgres:postgres@localhost:5436/recur").await?;
/// # Ok(()) }
/// ```
pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    connect_with(url.parse()?).await
}

/// Wie [`connect`], aber mit fertigen Verbindungsoptionen (z. B. in Tests).
///
/// `options(...)` hängt `search_path=data` an jede neue Verbindung.
pub async fn connect_with(options: PgConnectOptions) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .connect_with(options.options([("search_path", "data")]))
        .await
}

/// Führt alle Migrationen aus `migrations/` aus, die noch nicht angewendet sind.
///
/// Das Schema `data` wird vorher angelegt: sqlx legt seine Verwaltungstabelle
/// `_sqlx_migrations` schon vor der ersten Migration an, und auf einer leeren
/// DB gäbe es dafür sonst kein Schema. `sqlx::migrate!()` bettet die
/// SQL-Dateien beim Kompilieren in das Binary ein.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("CREATE SCHEMA IF NOT EXISTS data")
        .execute(pool)
        .await?;
    sqlx::migrate!().run(pool).await?;
    Ok(())
}
