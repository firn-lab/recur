//! Recur-Backend in Rust (Axum).
//!
//! Die Bibliothek baut nur den [`Router`]. Der Start des Servers
//! liegt in `main.rs`. So kann ein Test den Router direkt aufrufen, ohne einen
//! Port zu öffnen.

#![warn(missing_docs)]

use axum::{Json, Router, routing::get};
use serde_json::{Value, json};
use tower_http::trace::TraceLayer;

/// Baut den Router mit allen Routen der Anwendung.
///
/// Der `TraceLayer` loggt jede Anfrage (Methode, Pfad, Status, Dauer).
///
/// # Example
///
/// ```
/// let app = recur_backend::app();
/// ```
pub fn app() -> Router {
    Router::new()
        .route("/api/health", get(health))
        .layer(TraceLayer::new_for_http())
}

/// `GET /api/health`: zeigt, dass der Prozess läuft.
///
/// Ein Handler ist eine `async fn`. Axum wandelt den Rückgabewert über das
/// Trait `IntoResponse` in eine HTTP-Antwort um. `Json<Value>` setzt Status
/// 200 und den Content-Type `application/json`.
async fn health() -> Json<Value> {
    Json(json!({ "status": "UP" }))
}
