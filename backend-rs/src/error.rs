//! Einheitliche Fehlerantworten (Spring: `GlobalExceptionHandler` + `ErrorResponse`).
//!
//! Handler geben `Result<T, AppError>` zurück. Axum wandelt einen `Err` über das
//! Trait [`IntoResponse`] in eine JSON-Antwort mit Status und `message` um.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

/// Fehler, die ein Handler an den Client zurückgeben kann.
#[derive(Debug)]
pub enum AppError {
    /// 401: Token fehlt oder ist ungültig.
    Unauthorized(&'static str),
    /// 403: Anfrage ist authentifiziert, aber nicht erlaubt.
    Forbidden(&'static str),
    /// 409: Die Anfrage widerspricht dem bestehenden Zustand.
    Conflict(&'static str),
    /// 503: Ein externer Dienst (z. B. Clerk) ist nicht erreichbar.
    ServiceUnavailable(&'static str),
    /// 500: Unerwarteter Fehler. Die Ursache wird nur geloggt, nie an den Client gegeben.
    Internal,
}

impl AppError {
    /// Status und Meldung für die Antwort.
    fn parts(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Unauthorized(message) => (StatusCode::UNAUTHORIZED, message),
            Self::Forbidden(message) => (StatusCode::FORBIDDEN, message),
            Self::Conflict(message) => (StatusCode::CONFLICT, message),
            Self::ServiceUnavailable(message) => (StatusCode::SERVICE_UNAVAILABLE, message),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "Interner Serverfehler"),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = self.parts();
        let body = json!({
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "status": status.as_u16(),
            "error": status.canonical_reason().unwrap_or_default(),
            "message": message,
        });
        (status, Json(body)).into_response()
    }
}

/// Erlaubt `?` auf `sqlx`-Fehlern: Sie werden geloggt und als 500 beantwortet.
impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!("DB-Fehler: {error}");
        Self::Internal
    }
}
