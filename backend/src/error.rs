//! Einheitliche Fehlerantworten (Spring: `GlobalExceptionHandler` + `ErrorResponse`).
//!
//! Handler geben `Result<T, AppError>` zurück. Axum wandelt einen `Err` über das
//! Trait [`IntoResponse`] in eine JSON-Antwort mit Status und `message` um.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

/// Fehler, die ein Handler an den Client zurückgeben kann.
#[derive(Debug)]
pub enum AppError {
    /// 400: Ungültige Anfrage (Validierung, fachliche Regel, kaputtes JSON).
    BadRequest(String),
    /// 404: Die Ressource existiert nicht (oder gehört jemand anderem).
    NotFound(String),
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
    fn parts(&self) -> (StatusCode, String) {
        match self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message.clone()),
            Self::NotFound(message) => (StatusCode::NOT_FOUND, message.clone()),
            Self::Unauthorized(message) => (StatusCode::UNAUTHORIZED, message.to_string()),
            Self::Forbidden(message) => (StatusCode::FORBIDDEN, message.to_string()),
            Self::Conflict(message) => (StatusCode::CONFLICT, message.to_string()),
            Self::ServiceUnavailable(message) => {
                (StatusCode::SERVICE_UNAVAILABLE, message.to_string())
            }
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Interner Serverfehler".to_string(),
            ),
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

/// Sammelt Validierungsfehler pro Feld und formatiert sie wie Spring
/// (`{feld=Meldung, ...}`, alphabetisch nach Feldname).
#[derive(Default)]
pub struct FieldErrors(BTreeMap<&'static str, &'static str>);

impl FieldErrors {
    /// Merkt sich einen Fehler für ein Feld (ein Feld hat höchstens einen).
    pub fn add(&mut self, field: &'static str, message: &'static str) {
        self.0.insert(field, message);
    }

    /// `Ok`, wenn kein Fehler gesammelt wurde, sonst ein 400 mit allen Meldungen.
    pub fn finish(self) -> Result<(), AppError> {
        if self.0.is_empty() {
            return Ok(());
        }
        let parts: Vec<String> = self.0.iter().map(|(f, m)| format!("{f}={m}")).collect();
        Err(AppError::BadRequest(format!("{{{}}}", parts.join(", "))))
    }
}

/// Erlaubt `?` auf `sqlx`-Fehlern: Sie werden geloggt und als 500 beantwortet.
impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!("DB-Fehler: {error}");
        Self::Internal
    }
}

/// Kaputtes oder unvollständiges JSON (auch ein unbekannter Enum-Wert) ergibt 400.
impl From<JsonRejection> for AppError {
    fn from(_: JsonRejection) -> Self {
        Self::BadRequest("Request body contains invalid JSON".into())
    }
}

/// Ungültiger Pfad-Parameter (z. B. keine UUID) ergibt 400.
impl From<PathRejection> for AppError {
    fn from(_: PathRejection) -> Self {
        Self::BadRequest("Ungültiger Pfad-Parameter".into())
    }
}

/// Ungültiger Query-Parameter (z. B. `archived=abc`) ergibt 400.
impl From<QueryRejection> for AppError {
    fn from(_: QueryRejection) -> Self {
        Self::BadRequest("Ungültiger Query-Parameter".into())
    }
}
