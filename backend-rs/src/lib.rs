//! Recur-Backend in Rust (Axum).
//!
//! Die Bibliothek baut nur den [`Router`]. Der Start des Servers
//! liegt in `main.rs`. So kann ein Test den Router direkt aufrufen, ohne einen
//! Port zu öffnen.

#![warn(missing_docs)]

pub mod db;

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

/// Baut den Router mit allen Routen der Anwendung.
///
/// Der `TraceLayer` loggt jede Anfrage (Methode, Pfad, Status, Dauer).
/// `with_state` macht den DB-Pool für alle Handler verfügbar (siehe `State`
/// im Handler `health`).
pub fn app(pool: PgPool) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .layer(TraceLayer::new_for_http())
        .with_state(pool)
}

/// `GET /api/health`: zeigt, dass der Prozess läuft und die DB antwortet.
///
/// Ein Handler ist eine `async fn`. Der Parameter `State<PgPool>` ist ein
/// *Extractor*: Axum liefert den Pool, der in [`app`] mit `with_state`
/// hinterlegt wurde. Der Rückgabewert (Status plus JSON) wird über das Trait
/// `IntoResponse` in eine HTTP-Antwort umgewandelt.
///
/// Antwort: `200 {"status":"UP"}`, bei DB-Fehler `503 {"status":"DOWN"}`.
async fn health(State(pool): State<PgPool>) -> (StatusCode, Json<Value>) {
    // `query!` prüft das SQL beim Kompilieren gegen die DB.
    match sqlx::query!(r#"SELECT 1 AS "ok!""#).fetch_one(&pool).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "status": "UP" }))),
        Err(error) => {
            tracing::error!("Health-Check: DB nicht erreichbar: {error}");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "DOWN" })),
            )
        }
    }
}
