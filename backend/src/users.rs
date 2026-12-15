//! Lokale User (`app_user`) und der Endpunkt `GET /api/auth/me`.

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    clerk::{self, ClerkError, ClerkUser},
    error::{AppError, FieldErrors},
    extract::AppJson,
    tasks,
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
    /// ID des Users bei Clerk. Geht nie an den Client.
    #[serde(skip)]
    pub clerk_user_id: Option<String>,
}

/// `GET /api/auth/me`: der angemeldete User.
pub async fn me(AuthUser(user): AuthUser) -> Json<User> {
    Json(user)
}

/// Body von `PATCH /api/auth/me`. Wie in Spring werden Vorname, Nachname und
/// Avatar-URL immer zusammen ersetzt; die E-Mail lässt sich nicht ändern.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfile {
    first_name: Option<String>,
    last_name: Option<String>,
    avatar_url: Option<String>,
}

/// Geprüfte Profilwerte (leere Texte sind schon zu `None` geworden).
struct Profile {
    first_name: String,
    last_name: Option<String>,
    avatar_url: Option<String>,
}

/// Leerer oder nur aus Leerzeichen bestehender Text wird zu `None`.
fn non_blank(text: Option<String>) -> Option<String> {
    text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

impl UpdateProfile {
    /// Prüft die Felder (Spaltenlänge `varchar(255)`, Avatar nur als `http(s)`-URL).
    fn validate(self) -> Result<Profile, AppError> {
        let first_name = non_blank(self.first_name);
        let last_name = non_blank(self.last_name);
        let avatar_url = non_blank(self.avatar_url);

        let mut errors = FieldErrors::default();
        match &first_name {
            None => errors.add("firstName", "Vorname ist erforderlich"),
            Some(name) if name.chars().count() > MAX_LEN => {
                errors.add("firstName", "Vorname darf maximal 255 Zeichen lang sein")
            }
            Some(_) => {}
        }
        if last_name
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_LEN)
        {
            errors.add("lastName", "Nachname darf maximal 255 Zeichen lang sein");
        }
        if let Some(url) = &avatar_url {
            if url.chars().count() > MAX_LEN {
                errors.add("avatarUrl", "Avatar-URL darf maximal 255 Zeichen lang sein");
            } else if !is_http_url(url) {
                errors.add("avatarUrl", "Ungültige URL");
            }
        }
        errors.finish()?;

        Ok(Profile {
            first_name: first_name.ok_or(AppError::Internal)?,
            last_name,
            avatar_url,
        })
    }
}

/// Maximale Länge der Textspalten in `app_user` (`varchar(255)`).
const MAX_LEN: usize = 255;

/// Ist `text` eine gültige URL mit Schema `http` oder `https`?
fn is_http_url(text: &str) -> bool {
    url::Url::parse(text).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// `PATCH /api/auth/me`: ändert Vorname, Nachname und Avatar des Users.
pub async fn update_me(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppJson(body): AppJson<UpdateProfile>,
) -> Result<Json<User>, AppError> {
    let profile = body.validate()?;
    let updated = sqlx::query_as!(
        User,
        "UPDATE app_user SET first_name = $2, last_name = $3, avatar_url = $4
         WHERE id = $1
         RETURNING id, email, first_name, last_name, avatar_url, enabled, clerk_user_id",
        user.id,
        profile.first_name,
        profile.last_name,
        profile.avatar_url
    )
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(updated))
}

/// `DELETE /api/auth/me`: löscht das Konto samt aller Daten, danach den Clerk-User.
///
/// Erst die DB (eine Transaktion), dann Clerk: Scheitert Clerk, antwortet das
/// Backend mit 503, die Daten sind aber schon weg. Ein erneuter Versuch klappt,
/// weil das Token noch gültig ist: Das Backend legt den User leer neu an und
/// löscht ihn samt Clerk-User wieder.
pub async fn delete_me(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<StatusCode, AppError> {
    let mut tx = state.pool.begin().await?;
    // `task.user_id` ist nullable (SET NULL, siehe Migration 0004): Die Tasks
    // müssen vorher explizit weg, sonst blieben sie ohne Besitzer zurück.
    tasks::queries::delete(&mut tx, user.id, None).await?;
    // Alles Übrige (Settings, Push, Logs, Override, Alt-Tabellen) folgt per FK.
    sqlx::query!("DELETE FROM app_user WHERE id = $1", user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    if let Some(clerk_user_id) = &user.clerk_user_id {
        let config = state.auth.config();
        clerk::delete_user(
            state.auth.http(),
            &config.api_url,
            &config.secret_key,
            clerk_user_id,
        )
        .await
        .map_err(|_| {
            AppError::ServiceUnavailable(
                "Dein Konto wurde in Recur gelöscht, der Anmeldedienst war aber nicht erreichbar. Bitte versuche es erneut.",
            )
        })?;
    }
    Ok(StatusCode::NO_CONTENT)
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
        "SELECT id, email, first_name, last_name, avatar_url, enabled, clerk_user_id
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
         RETURNING id, email, first_name, last_name, avatar_url, enabled, clerk_user_id",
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
         RETURNING id, email, first_name, last_name, avatar_url, enabled, clerk_user_id",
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
