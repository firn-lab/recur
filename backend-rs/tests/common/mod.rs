//! Gemeinsame Test-Hilfen: Mock-Clerk, Token-Signierung und Request-Helfer.
#![allow(dead_code)] // jede Test-Datei nutzt nur einen Teil

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, Request, StatusCode},
    routing::get,
};
use http_body_util::BodyExt;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use recur_backend::{
    AppState,
    auth::{AuthConfig, Authenticator},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

/// Frontend-Origin, die der Test-Authenticator erlaubt.
pub const ORIGIN: &str = "http://localhost:3000";
/// Secret-Key, den der Mock-Clerk für die Backend API erwartet.
pub const SECRET_KEY: &str = "sk_test_secret";
/// `kid` des Test-Schlüssels (steht im JWKS-Fixture).
const KID: &str = "test-key-1";

/// Pool mit demselben `search_path=data` wie im Betrieb, auf der Test-DB.
pub async fn app_pool(test_pool: &PgPool) -> PgPool {
    recur_backend::db::connect_with(test_pool.connect_options().as_ref().clone())
        .await
        .unwrap()
}

/// Zustand des Mock-Clerk.
#[derive(Clone, Default)]
struct MockState {
    users: Arc<Mutex<HashMap<String, Value>>>,
    user_fetches: Arc<AtomicUsize>,
    jwks_fetches: Arc<AtomicUsize>,
    deleted: Arc<Mutex<Vec<String>>>,
    fail_deletes: Arc<AtomicBool>,
}

/// Lokaler Server, der JWKS und `GET /v1/users/{id}` wie Clerk ausliefert.
pub struct MockClerk {
    /// `http://127.0.0.1:<port>`, dient zugleich als Issuer und API-URL.
    pub url: String,
    state: MockState,
}

impl MockClerk {
    /// Startet den Mock auf einem freien Port.
    pub async fn start() -> Self {
        let state = MockState::default();
        let app = Router::new()
            .route("/.well-known/jwks.json", get(jwks))
            .route("/v1/users/{id}", get(user).delete(delete_user))
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { url, state }
    }

    /// Registriert einen Clerk-User mit primärer E-Mail.
    pub fn add_user(&self, id: &str, email: &str, verified: bool, first_name: Option<&str>) {
        let status = if verified { "verified" } else { "unverified" };
        self.state.users.lock().unwrap().insert(
            id.to_string(),
            json!({
                "first_name": first_name,
                "last_name": "Lovelace",
                "image_url": "https://img.example/avatar.png",
                "primary_email_address_id": "idn_1",
                "email_addresses": [{
                    "id": "idn_1",
                    "email_address": email,
                    "verification": { "status": status },
                }],
            }),
        );
    }

    /// Wie oft wurde `GET /v1/users/{id}` aufgerufen?
    pub fn user_fetches(&self) -> usize {
        self.state.user_fetches.load(Ordering::SeqCst)
    }

    /// Wie oft wurde das JWKS geladen?
    pub fn jwks_fetches(&self) -> usize {
        self.state.jwks_fetches.load(Ordering::SeqCst)
    }

    /// IDs der Clerk-User, die per `DELETE /v1/users/{id}` gelöscht wurden.
    pub fn deleted_users(&self) -> Vec<String> {
        self.state.deleted.lock().unwrap().clone()
    }

    /// Lässt `DELETE /v1/users/{id}` mit 500 scheitern (oder wieder funktionieren).
    pub fn fail_deletes(&self, fail: bool) {
        self.state.fail_deletes.store(fail, Ordering::SeqCst);
    }

    /// Baut den App-Zustand, der gegen diesen Mock prüft.
    pub fn app_state(&self, pool: PgPool) -> AppState {
        AppState {
            pool,
            auth: Arc::new(Authenticator::new(AuthConfig {
                issuer: self.url.clone(),
                authorized_parties: vec![ORIGIN.to_string()],
                secret_key: SECRET_KEY.to_string(),
                api_url: self.url.clone(),
            })),
        }
    }

    /// Gültiges Token für `sub` (eine Stunde gültig, richtige `iss`/`azp`).
    pub fn token(&self, sub: &str) -> String {
        self.token_with(json!({ "sub": sub }))
    }

    /// Token mit Standard-Claims, die `overrides` ersetzen oder (bei `null`) entfernen.
    pub fn token_with(&self, overrides: Value) -> String {
        sign(&self.url, overrides, KID)
    }

    /// Wie [`MockClerk::token_with`], aber mit anderer `kid` im Header.
    pub fn token_with_kid(&self, sub: &str, kid: &str) -> String {
        sign(&self.url, json!({ "sub": sub }), kid)
    }
}

/// Signiert ein Token mit dem Test-Schlüssel.
fn sign(issuer: &str, overrides: Value, kid: &str) -> String {
    let now = chrono::Utc::now().timestamp();
    let mut claims = json!({
        "iss": issuer,
        "azp": ORIGIN,
        "iat": now,
        "nbf": now - 5,
        "exp": now + 3600,
    });
    for (key, value) in overrides.as_object().unwrap() {
        if value.is_null() {
            claims.as_object_mut().unwrap().remove(key);
        } else {
            claims[key] = value.clone();
        }
    }
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.to_string());
    let key =
        EncodingKey::from_rsa_pem(include_bytes!("../fixtures/test_rsa_private.pem")).unwrap();
    encode(&header, &claims, &key).unwrap()
}

/// `GET /.well-known/jwks.json`
async fn jwks(State(state): State<MockState>) -> Json<Value> {
    state.jwks_fetches.fetch_add(1, Ordering::SeqCst);
    Json(serde_json::from_str(include_str!("../fixtures/test_jwks.json")).unwrap())
}

/// `GET /v1/users/{id}`: wie Clerk mit Bearer-Secret-Key, sonst 401/404.
async fn user(
    State(state): State<MockState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    state.user_fetches.fetch_add(1, Ordering::SeqCst);
    let expected = format!("Bearer {SECRET_KEY}");
    if headers.get("authorization").and_then(|v| v.to_str().ok()) != Some(expected.as_str()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    state
        .users
        .lock()
        .unwrap()
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

/// Ruft eine Route direkt am Router auf und gibt Status und JSON-Body zurück
/// (`Value::Null`, wenn die Antwort leer ist).
pub async fn send(
    state: &AppState,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let body = match body {
        Some(value) => {
            request = request.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = recur_backend::app(state.clone())
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Ruft `GET <path>` auf (siehe [`send`]).
pub async fn get_json(state: &AppState, path: &str, token: Option<&str>) -> (StatusCode, Value) {
    send(state, "GET", path, token, None).await
}

/// `DELETE /v1/users/{id}`: 404 für unbekannte User, 500 solange `fail_deletes` gesetzt ist.
async fn delete_user(
    State(state): State<MockState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> StatusCode {
    let expected = format!("Bearer {SECRET_KEY}");
    if headers.get("authorization").and_then(|v| v.to_str().ok()) != Some(expected.as_str()) {
        return StatusCode::UNAUTHORIZED;
    }
    if state.fail_deletes.load(Ordering::SeqCst) {
        return StatusCode::INTERNAL_SERVER_ERROR;
    }
    if state.users.lock().unwrap().remove(&id).is_none() {
        return StatusCode::NOT_FOUND;
    }
    state.deleted.lock().unwrap().push(id);
    StatusCode::OK
}
