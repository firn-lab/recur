//! Push-Endpunkte unter `/api/push` (Spring: `PushSubscriptionController`).

use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    error::{AppError, FieldErrors},
    extract::{AppJson, AppQuery},
    push::{Subscription, decode_keys},
};

/// Maximale Länge von `push_subscription.endpoint` (`varchar(1024)`).
const MAX_ENDPOINT_LEN: usize = 1024;

/// `GET /api/push/vapid-public-key`: der Schlüssel für `pushManager.subscribe`.
/// Ohne konfigurierte Keys kommt ein leerer Text, das Frontend zeigt dann
/// «serverseitig nicht konfiguriert».
pub async fn vapid_public_key(State(state): State<AppState>, AuthUser(_): AuthUser) -> Json<Value> {
    let key = state.push.as_ref().map_or("", |push| push.public_key());
    Json(json!({ "publicKey": key }))
}

/// Body von `POST /api/push/subscriptions`, wie `PushSubscription.toJSON()` im Browser.
#[derive(Debug, Deserialize)]
pub struct SubscribeBody {
    endpoint: Option<String>,
    keys: Option<Keys>,
}

/// Die Schlüssel der Subscription.
#[derive(Debug, Deserialize)]
struct Keys {
    p256dh: Option<String>,
    auth: Option<String>,
}

/// `POST /api/push/subscriptions`: meldet ein Gerät für Push an (201).
///
/// Idempotent: Derselbe Endpoint wird aktualisiert. Meldet sich ein anderer User
/// mit demselben Browser an, geht die Subscription an ihn über.
pub async fn subscribe(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppJson(body): AppJson<SubscribeBody>,
) -> Result<StatusCode, AppError> {
    let push = state.push.as_ref().ok_or(AppError::ServiceUnavailable(
        "Push-Benachrichtigungen sind serverseitig nicht konfiguriert",
    ))?;

    let endpoint = body
        .endpoint
        .map(|e| e.trim().to_string())
        .filter(|e| !e.is_empty());
    let (p256dh, auth) = match body.keys {
        Some(keys) => (
            keys.p256dh.filter(|k| !k.trim().is_empty()),
            keys.auth.filter(|k| !k.trim().is_empty()),
        ),
        None => (None, None),
    };

    let mut errors = FieldErrors::default();
    match &endpoint {
        None => errors.add("endpoint", "Endpoint ist erforderlich"),
        Some(e) if e.len() > MAX_ENDPOINT_LEN => errors.add("endpoint", "Endpoint ist zu lang"),
        Some(e) => {
            if let Err(message) = push.check_endpoint(e) {
                errors.add("endpoint", message);
            }
        }
    }
    match (&p256dh, &auth) {
        (Some(p256dh), Some(auth)) => {
            if let Err(message) = decode_keys(p256dh, auth) {
                errors.add("keys", message);
            }
        }
        _ => errors.add("keys", "Schlüssel sind erforderlich"),
    }
    errors.finish()?;

    let (Some(endpoint), Some(p256dh), Some(auth)) = (endpoint, p256dh, auth) else {
        return Err(AppError::Internal);
    };
    sqlx::query!(
        "INSERT INTO push_subscription (id, user_id, endpoint, p256dh_key, auth_key, date_created)
         VALUES ($1, $2, $3, $4, $5, now())
         ON CONFLICT (endpoint) DO UPDATE
             SET user_id = EXCLUDED.user_id,
                 p256dh_key = EXCLUDED.p256dh_key,
                 auth_key = EXCLUDED.auth_key",
        Uuid::new_v4(),
        user.id,
        endpoint,
        p256dh,
        auth
    )
    .execute(&state.pool)
    .await?;
    Ok(StatusCode::CREATED)
}

/// Query von `DELETE /api/push/subscriptions`.
#[derive(Debug, Deserialize)]
pub struct UnsubscribeQuery {
    endpoint: String,
}

/// `DELETE /api/push/subscriptions?endpoint=...`: meldet ein Gerät ab (204).
/// Es lassen sich nur eigene Subscriptions löschen; bei einer fremden oder
/// unbekannten passiert nichts (gleiche Antwort, damit nichts verraten wird).
pub async fn unsubscribe(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppQuery(query): AppQuery<UnsubscribeQuery>,
) -> Result<StatusCode, AppError> {
    sqlx::query!(
        "DELETE FROM push_subscription WHERE endpoint = $1 AND user_id = $2",
        query.endpoint,
        user.id
    )
    .execute(&state.pool)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Alle Subscriptions eines Users (für den Versand).
pub async fn of_user(
    db: impl sqlx::PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Vec<Subscription>, AppError> {
    Ok(sqlx::query!(
        "SELECT endpoint, p256dh_key, auth_key FROM push_subscription WHERE user_id = $1",
        user_id
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|row| Subscription {
        endpoint: row.endpoint,
        p256dh: row.p256dh_key,
        auth: row.auth_key,
    })
    .collect())
}

/// Löscht eine Subscription (der Push-Dienst meldete 404/410).
pub async fn remove(db: impl sqlx::PgExecutor<'_>, endpoint: &str) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM push_subscription WHERE endpoint = $1",
        endpoint
    )
    .execute(db)
    .await?;
    Ok(())
}
