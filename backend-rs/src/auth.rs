//! Token-Prüfung für Clerk-Session-Tokens (JWT, RS256).
//!
//! Ablauf pro Request: `Authorization: Bearer <token>` lesen, Signatur über das
//! JWKS von Clerk prüfen, Claims prüfen (`exp`, `nbf`, `iss`, `azp`), dann den
//! lokalen User zur Clerk-ID suchen oder beim ersten Login anlegen.

use std::time::{Duration, Instant};

use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::{AppState, error::AppError, users::User};

/// Wie lange nach einem JWKS-Abruf kein weiterer Abruf wegen unbekannter `kid` stattfindet.
/// Verhindert, dass gefälschte Tokens mit zufälliger `kid` Clerk bombardieren.
const JWKS_REFRESH_COOLDOWN: Duration = Duration::from_secs(60);

/// Einstellungen der Token-Prüfung.
#[derive(Debug, Clone)]
pub struct AuthConfig {
    /// Aussteller (`iss`) der Tokens, die Frontend-API-URL der Clerk-Instanz,
    /// ohne Slash am Ende. Das JWKS liegt unter `<issuer>/.well-known/jwks.json`.
    pub issuer: String,
    /// Erlaubte Herkunft (`azp`) der Tokens, also die Origins unseres Frontends.
    pub authorized_parties: Vec<String>,
    /// Secret-Key für die Clerk Backend API.
    pub secret_key: String,
    /// Basis-URL der Clerk Backend API.
    pub api_url: String,
}

/// Die Claims, die wir aus dem Token lesen.
#[derive(Deserialize)]
struct Claims {
    /// Clerk-User-ID.
    sub: String,
    /// Herkunft des Frontends, das das Token angefordert hat.
    azp: Option<String>,
}

/// Zwischengespeichertes JWKS.
#[derive(Default)]
struct Jwks {
    keys: Option<JwkSet>,
    fetched_at: Option<Instant>,
}

/// Prüft Tokens und holt bei Bedarf Daten von Clerk.
///
/// Wird einmal gebaut und über [`AppState`] geteilt; der Schlüssel-Cache liegt
/// hinter einem `RwLock` (viele gleichzeitige Leser, ein Schreiber).
pub struct Authenticator {
    config: AuthConfig,
    http: reqwest::Client,
    jwks: RwLock<Jwks>,
}

impl Authenticator {
    /// Baut den Authenticator. Es wird noch nichts abgerufen, das JWKS lädt der erste Request.
    pub fn new(config: AuthConfig) -> Self {
        Self {
            config,
            http: reqwest::Client::new(),
            jwks: RwLock::default(),
        }
    }

    /// Einstellungen (für den Clerk-API-Aufruf in `users`).
    pub fn config(&self) -> &AuthConfig {
        &self.config
    }

    /// HTTP-Client (für den Clerk-API-Aufruf in `users`).
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Prüft ein Token und gibt die Clerk-User-ID (`sub`) zurück.
    pub async fn verify(&self, token: &str) -> Result<String, AppError> {
        const INVALID: AppError = AppError::Unauthorized("Ungültiges Token");

        let header = decode_header(token).map_err(|_| INVALID)?;
        let kid = header.kid.ok_or(INVALID)?;
        let key = self.decoding_key(&kid).await?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[&self.config.issuer]);
        validation.set_required_spec_claims(&["exp", "iss", "sub"]);
        validation.validate_nbf = true;
        let claims = decode::<Claims>(token, &key, &validation)
            .map_err(|error| {
                tracing::debug!("Token abgelehnt: {error}");
                INVALID
            })?
            .claims;

        // `azp` muss vorhanden sein und zu unserem Frontend gehören.
        let allowed = claims
            .azp
            .as_deref()
            .is_some_and(|azp| self.config.authorized_parties.iter().any(|p| p == azp));
        if !allowed {
            return Err(INVALID);
        }
        Ok(claims.sub)
    }

    /// Sucht den Schlüssel zur `kid` im Cache und lädt das JWKS bei Bedarf neu.
    async fn decoding_key(&self, kid: &str) -> Result<DecodingKey, AppError> {
        let cached = {
            let jwks = self.jwks.read().await;
            self.cached_key(&jwks, kid)
        };
        if let Some(key) = cached {
            return Ok(key);
        }

        // Unbekannte `kid`: JWKS neu laden (Clerk rotiert Schlüssel), aber höchstens
        // einmal pro Cooldown. Der Schreib-Lock sorgt dafür, dass parallele Requests
        // nicht alle gleichzeitig laden.
        let mut jwks = self.jwks.write().await;
        if let Some(key) = self.cached_key(&jwks, kid) {
            return Ok(key); // ein anderer Request war schneller
        }
        if jwks
            .fetched_at
            .is_some_and(|at| at.elapsed() < JWKS_REFRESH_COOLDOWN)
        {
            return Err(AppError::Unauthorized("Ungültiges Token"));
        }
        let url = format!("{}/.well-known/jwks.json", self.config.issuer);
        let fetched = async {
            self.http
                .get(&url)
                .timeout(Duration::from_secs(5))
                .send()
                .await?
                .error_for_status()?
                .json::<JwkSet>()
                .await
        }
        .await
        .map_err(|error| {
            tracing::error!("JWKS konnte nicht geladen werden: {error}");
            AppError::ServiceUnavailable("Authentifizierungsdienst nicht erreichbar")
        })?;
        jwks.keys = Some(fetched);
        jwks.fetched_at = Some(Instant::now());
        self.cached_key(&jwks, kid)
            .ok_or(AppError::Unauthorized("Ungültiges Token"))
    }

    /// Schlüssel zur `kid` aus dem Cache, falls vorhanden.
    fn cached_key(&self, jwks: &Jwks, kid: &str) -> Option<DecodingKey> {
        let jwk = jwks.keys.as_ref()?.find(kid)?;
        DecodingKey::from_jwk(jwk).ok()
    }
}

/// Extractor für geschützte Routen: Ein Handler mit `AuthUser` als Parameter
/// läuft nur mit gültigem Token und bekommt den lokalen User.
///
/// Das Gegenstück in Spring ist der `JwtAuthenticationFilter` samt
/// `SecurityContextHolder`. Alle Abfragen eines Handlers laufen über
/// `user.id`, damit jeder nur seine eigenen Daten sieht.
pub struct AuthUser(pub User);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized("Nicht angemeldet"))?;

        let clerk_user_id = state.auth.verify(token).await?;
        let user = crate::users::resolve(state, &clerk_user_id).await?;
        if user.enabled == Some(false) {
            return Err(AppError::Forbidden("Konto ist deaktiviert"));
        }
        Ok(Self(user))
    }
}
