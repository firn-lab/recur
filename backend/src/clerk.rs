//! Client für die Clerk Backend API (nur das, was wir brauchen).

use std::time::Duration;

use serde::Deserialize;

/// Ein Clerk-User, reduziert auf die Felder, die wir in `app_user` übernehmen.
#[derive(Debug, Clone, PartialEq)]
pub struct ClerkUser {
    /// Primäre E-Mail-Adresse.
    pub email: String,
    /// Ob Clerk die primäre E-Mail als verifiziert meldet (bei Google immer).
    pub email_verified: bool,
    /// Vorname, falls vorhanden.
    pub first_name: Option<String>,
    /// Nachname, falls vorhanden.
    pub last_name: Option<String>,
    /// URL des Profilbilds, falls vorhanden.
    pub image_url: Option<String>,
}

/// Fehler beim Abruf eines Clerk-Users.
#[derive(Debug)]
pub enum ClerkError {
    /// Clerk nicht erreichbar oder antwortet mit einem Fehlerstatus.
    Unavailable,
    /// Der User hat keine primäre E-Mail-Adresse.
    NoEmail,
}

/// Rohe Antwort von `GET /v1/users/{id}` (nur die benutzten Felder).
#[derive(Deserialize)]
struct RawUser {
    first_name: Option<String>,
    last_name: Option<String>,
    image_url: Option<String>,
    primary_email_address_id: Option<String>,
    email_addresses: Vec<RawEmail>,
}

/// Eine E-Mail-Adresse eines Clerk-Users.
#[derive(Deserialize)]
struct RawEmail {
    id: String,
    email_address: String,
    verification: Option<RawVerification>,
}

/// Verifizierungsstatus einer E-Mail-Adresse.
#[derive(Deserialize)]
struct RawVerification {
    status: String,
}

/// Ruft `GET {api_url}/v1/users/{id}` mit dem Secret-Key auf.
pub async fn fetch_user(
    http: &reqwest::Client,
    api_url: &str,
    secret_key: &str,
    clerk_user_id: &str,
) -> Result<ClerkUser, ClerkError> {
    let response = http
        .get(format!("{api_url}/v1/users/{clerk_user_id}"))
        .bearer_auth(secret_key)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|error| {
            tracing::error!("Clerk-API nicht erreichbar: {error}");
            ClerkError::Unavailable
        })?;
    let raw: RawUser = response.json().await.map_err(|error| {
        tracing::error!("Clerk-API: unerwartete Antwort: {error}");
        ClerkError::Unavailable
    })?;

    let email = raw
        .email_addresses
        .into_iter()
        .find(|email| Some(&email.id) == raw.primary_email_address_id.as_ref())
        .ok_or(ClerkError::NoEmail)?;
    Ok(ClerkUser {
        email_verified: email
            .verification
            .is_some_and(|verification| verification.status == "verified"),
        email: email.email_address,
        first_name: raw.first_name.filter(|name| !name.is_empty()),
        last_name: raw.last_name.filter(|name| !name.is_empty()),
        image_url: raw.image_url,
    })
}

/// Löscht einen Clerk-User (`DELETE {api_url}/v1/users/{id}`). Ein bereits
/// gelöschter User (404) zählt als Erfolg, damit ein Retry möglich ist.
pub async fn delete_user(
    http: &reqwest::Client,
    api_url: &str,
    secret_key: &str,
    clerk_user_id: &str,
) -> Result<(), ClerkError> {
    let response = http
        .delete(format!("{api_url}/v1/users/{clerk_user_id}"))
        .bearer_auth(secret_key)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|error| {
            tracing::error!("Clerk-API nicht erreichbar: {error}");
            ClerkError::Unavailable
        })?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(());
    }
    response.error_for_status().map(|_| ()).map_err(|error| {
        tracing::error!("Clerk-API: User konnte nicht gelöscht werden: {error}");
        ClerkError::Unavailable
    })
}
