//! Benachrichtigungs-Einstellungen unter `/api/auth/me/notification-settings`
//! (Spring: `NotificationSettingsController`).

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    error::AppError,
    extract::AppJson,
    tasks::model::{ReminderLeadTime, enum_from_db, enum_to_db},
};

/// Die Einstellungen eines Users, wie sie an den Client gehen.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Wird gespeichert, hat aber keine Wirkung: Der E-Mail-Versand ist gestrichen.
    email_enabled: bool,
    /// Push-Benachrichtigungen an/aus.
    push_enabled: bool,
    /// Standard-Vorlauf der Erinnerung; ein Task kann ihn überschreiben.
    reminder_lead_time: ReminderLeadTime,
}

/// Body von `PATCH`: gesetzte Felder werden geändert, `null` oder fehlend nicht.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    email_enabled: Option<bool>,
    push_enabled: Option<bool>,
    reminder_lead_time: Option<ReminderLeadTime>,
}

/// Legt die Zeile mit den Standardwerten an, falls es sie noch nicht gibt (wie
/// Spring bei Bestandsnutzern), und liest sie.
async fn ensure_and_load(state: &AppState, user_id: Uuid) -> Result<Settings, AppError> {
    sqlx::query!(
        "INSERT INTO notification_settings (id, user_id) VALUES ($1, $2)
         ON CONFLICT (user_id) DO NOTHING",
        Uuid::new_v4(),
        user_id
    )
    .execute(&state.pool)
    .await?;
    let row = sqlx::query!(
        "SELECT email_enabled, push_enabled, reminder_lead_time
         FROM notification_settings WHERE user_id = $1",
        user_id
    )
    .fetch_one(&state.pool)
    .await?;
    Ok(Settings {
        email_enabled: row.email_enabled,
        push_enabled: row.push_enabled,
        reminder_lead_time: enum_from_db(&row.reminder_lead_time)?,
    })
}

/// `GET /api/auth/me/notification-settings`
pub async fn get(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<Settings>, AppError> {
    Ok(Json(ensure_and_load(&state, user.id).await?))
}

/// `PATCH /api/auth/me/notification-settings`
pub async fn patch(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppJson(body): AppJson<SettingsPatch>,
) -> Result<Json<Settings>, AppError> {
    ensure_and_load(&state, user.id).await?;
    sqlx::query!(
        "UPDATE notification_settings
         SET email_enabled = COALESCE($2, email_enabled),
             push_enabled = COALESCE($3, push_enabled),
             reminder_lead_time = COALESCE($4, reminder_lead_time)
         WHERE user_id = $1",
        user.id,
        body.email_enabled,
        body.push_enabled,
        body.reminder_lead_time.as_ref().map(enum_to_db)
    )
    .execute(&state.pool)
    .await?;
    Ok(Json(ensure_and_load(&state, user.id).await?))
}
