//! Recur-Backend in Rust (Axum).
//!
//! Die Bibliothek baut nur den [`Router`]. Der Start des Servers
//! liegt in `main.rs`. So kann ein Test den Router direkt aufrufen, ohne einen
//! Port zu öffnen.

#![warn(missing_docs)]

pub mod auth;
pub mod clerk;
pub mod config;
pub mod db;
pub mod error;
pub mod users;

use std::sync::Arc;

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

use crate::auth::Authenticator;

/// Gemeinsamer Zustand, den Axum jedem Handler und Extractor bereitstellt.
///
/// `Clone` ist billig: `PgPool` und `Arc` kopieren nur einen Zeiger.
#[derive(Clone)]
pub struct AppState {
    /// Verbindungspool zur Datenbank.
    pub pool: PgPool,
    /// Token-Prüfung (geteilt, hält den JWKS-Cache).
    pub auth: Arc<Authenticator>,
}

/// Baut den Router mit allen Routen der Anwendung.
///
/// Der `TraceLayer` loggt jede Anfrage (Methode, Pfad, Status, Dauer).
/// `with_state` macht den [`AppState`] für alle Handler verfügbar (siehe `State`
/// im Handler `health`).
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/me", get(users::me))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// `GET /api/health`: zeigt, dass der Prozess läuft und die DB antwortet.
///
/// Ein Handler ist eine `async fn`. Der Parameter `State<AppState>` ist ein
/// *Extractor*: Axum liefert den Zustand, der in [`app`] mit `with_state`
/// hinterlegt wurde. Der Rückgabewert (Status plus JSON) wird über das Trait
/// `IntoResponse` in eine HTTP-Antwort umgewandelt.
///
/// Antwort: `200 {"status":"UP"}`, bei DB-Fehler `503 {"status":"DOWN"}`.
async fn health(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    // `query!` prüft das SQL beim Kompilieren gegen die DB.
    match sqlx::query!(r#"SELECT 1 AS "ok!""#)
        .fetch_one(&state.pool)
        .await
    {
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
