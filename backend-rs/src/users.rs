//! Lokale User (`app_user`) und der Endpunkt `GET /api/auth/me`.

use axum::Json;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    clerk::{self, ClerkError, ClerkUser},
    error::AppError,
};

/// Maximale Länge von `app_user.avatar_url` (`varchar(255)`).
const AVATAR_URL_MAX_LEN: usize = 255;

/// Ein User, wie er an den Client geht (`camelCase`, wie im Frontend-Type `UserResponse`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    /// Lokale ID (UUID).
    pub id: Uuid,
    /// E-Mail-Adresse.
    pub email: String,
    /// Vorname.
    pub first_name: String,
    /// Nachname.
    pub last_name: Option<String>,
    /// URL des Profilbilds.
    pub avatar_url: Option<String>,
    /// `Some(false)` heisst: Konto gesperrt. Geht nie an den Client.
    #[serde(skip)]
    pub enabled: Option<bool>,
}

/// `GET /api/auth/me`: der angemeldete User.
pub async fn me(AuthUser(user): AuthUser) -> Json<User> {
    Json(user)
}

/// Findet den lokalen User zur Clerk-ID oder legt ihn beim ersten Login an.
///
/// Beim ersten Login holt das Backend die Profildaten einmalig von Clerk
/// (das Session-Token enthält nur die ID).
pub async fn resolve(state: &AppState, clerk_user_id: &str) -> Result<User, AppError> {
    if let Some(user) = find_by_clerk_id(&state.pool, clerk_user_id).await? {
        return Ok(user);
    }

    let config = state.auth.config();
    let clerk_user = clerk::fetch_user(
        state.auth.http(),
        &config.api_url,
        &config.secret_key,
        clerk_user_id,
    )
    .await
    .map_err(|error| match error {
        ClerkError::Unavailable => {
            AppError::ServiceUnavailable("Authentifizierungsdienst nicht erreichbar")
        }
        ClerkError::NoEmail => AppError::Forbidden("Keine E-Mail-Adresse hinterlegt"),
    })?;
    if !clerk_user.email_verified {
        return Err(AppError::Forbidden("E-Mail-Adresse nicht verifiziert"));
    }
    link_or_create(&state.pool, clerk_user_id, &clerk_user).await
}

/// Sucht den User zur Clerk-ID.
async fn find_by_clerk_id(pool: &PgPool, clerk_user_id: &str) -> Result<Option<User>, AppError> {
    Ok(sqlx::query_as!(
        User,
        "SELECT id, email, first_name, last_name, avatar_url, enabled
         FROM app_user WHERE clerk_user_id = $1",
        clerk_user_id
    )
    .fetch_optional(pool)
    .await?)
}

/// Verknüpft ein bestehendes Konto per verifizierter E-Mail mit Clerk oder legt ein neues an.
///
/// Nur Zeilen mit `email_verified = true` und ohne bestehende Clerk-ID werden
/// verknüpft: Ein unverifiziertes Spring-Konto mit fremder Adresse darf nie
/// durch einen Clerk-Login übernommen werden (und umgekehrt).
async fn link_or_create(
    pool: &PgPool,
    clerk_user_id: &str,
    clerk_user: &ClerkUser,
) -> Result<User, AppError> {
    let linked = sqlx::query_as!(
        User,
        "UPDATE app_user SET clerk_user_id = $1
         WHERE lower(email) = lower($2) AND email_verified AND clerk_user_id IS NULL
         RETURNING id, email, first_name, last_name, avatar_url, enabled",
        clerk_user_id,
        clerk_user.email
    )
    .fetch_optional(pool)
    .await?;
    if let Some(user) = linked {
        return Ok(user);
    }

    // `app_user.first_name` ist NOT NULL: ohne Namen von Google dient der Teil vor dem @.
    let first_name = clerk_user.first_name.clone().unwrap_or_else(|| {
        clerk_user
            .email
            .split('@')
            .next()
            .unwrap_or_default()
            .to_string()
    });
    let avatar_url = clerk_user
        .image_url
        .clone()
        .filter(|url| url.len() <= AVATAR_URL_MAX_LEN);

    // `ON CONFLICT (clerk_user_id)`: Starten zwei Requests desselben neuen Users
    // gleichzeitig, gewinnt einer, der andere bekommt dieselbe Zeile zurück.
    let created = sqlx::query_as!(
        User,
        "INSERT INTO app_user (id, email, first_name, last_name, avatar_url, clerk_user_id)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (clerk_user_id) DO UPDATE SET clerk_user_id = EXCLUDED.clerk_user_id
         RETURNING id, email, first_name, last_name, avatar_url, enabled",
        Uuid::new_v4(),
        clerk_user.email,
        first_name,
        clerk_user.last_name,
        avatar_url,
        clerk_user_id
    )
    .fetch_one(pool)
    .await;

    match created {
        Ok(user) => Ok(user),
        // Die E-Mail gehört schon einer Zeile, die wir nicht verknüpfen durften.
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => Err(
            AppError::Conflict("Ein Konto mit dieser E-Mail-Adresse existiert bereits"),
        ),
        Err(error) => Err(error.into()),
    }
}
