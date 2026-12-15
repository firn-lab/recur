//! Integrationstests für die Token-Prüfung und `GET /api/auth/me`.
//! Clerk wird durch einen lokalen Mock ersetzt (`common::MockClerk`).

mod common;

use axum::http::StatusCode;
use common::{MockClerk, app_pool, get_json};
use recur_backend::{AppState, db};
use serde_json::json;
use sqlx::PgPool;

/// Migrierte Test-DB plus Mock-Clerk, in dem `user_ada` registriert ist.
async fn setup(test_pool: &PgPool) -> (MockClerk, AppState) {
    let pool = app_pool(test_pool).await;
    db::migrate(&pool).await.unwrap();
    let clerk = MockClerk::start().await;
    clerk.add_user("user_ada", "ada@example.com", true, Some("Ada"));
    let state = clerk.app_state(pool);
    (clerk, state)
}

async fn me(state: &AppState, token: Option<&str>) -> (StatusCode, serde_json::Value) {
    get_json(state, "/api/auth/me", token).await
}

#[sqlx::test(migrations = false)]
async fn rejects_missing_and_garbage_token(pool: PgPool) {
    let (_clerk, state) = setup(&pool).await;
    assert_eq!(me(&state, None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        me(&state, Some("kein.jwt")).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrations = false)]
async fn rejects_invalid_claims(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    let now = chrono::Utc::now().timestamp();
    let cases = [
        (
            "falscher Issuer",
            json!({ "sub": "user_ada", "iss": "https://evil.example" }),
        ),
        (
            "abgelaufen",
            json!({ "sub": "user_ada", "exp": now - 3600 }),
        ),
        (
            "noch nicht gültig",
            json!({ "sub": "user_ada", "nbf": now + 3600 }),
        ),
        (
            "fremde azp",
            json!({ "sub": "user_ada", "azp": "https://evil.example" }),
        ),
        ("azp fehlt", json!({ "sub": "user_ada", "azp": null })),
        ("sub fehlt", json!({ "sub": null })),
    ];
    for (name, claims) in cases {
        let token = clerk.token_with(claims);
        let (status, _) = me(&state, Some(&token)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name}");
    }
}

#[sqlx::test(migrations = false)]
async fn rejects_tampered_signature(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    let mut token = clerk.token("user_ada");
    // Letztes Zeichen der Signatur ändern.
    let last = token.pop().unwrap();
    token.push(if last == 'A' { 'B' } else { 'A' });
    assert_eq!(me(&state, Some(&token)).await.0, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = false)]
async fn unknown_kid_is_rejected_and_jwks_reload_is_rate_limited(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    for _ in 0..3 {
        let token = clerk.token_with_kid("user_ada", "unbekannt");
        assert_eq!(me(&state, Some(&token)).await.0, StatusCode::UNAUTHORIZED);
    }
    // Erster Request lädt das JWKS, die weiteren fallen in den Cooldown.
    assert_eq!(clerk.jwks_fetches(), 1);
}

#[sqlx::test(migrations = false)]
async fn first_login_creates_user_and_later_requests_skip_clerk(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    let token = clerk.token("user_ada");

    let (status, body) = me(&state, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["email"], "ada@example.com");
    assert_eq!(body["firstName"], "Ada");
    assert_eq!(body["lastName"], "Lovelace");
    assert_eq!(body["avatarUrl"], "https://img.example/avatar.png");
    assert!(body["id"].is_string());
    assert!(
        body.get("enabled").is_none(),
        "interne Felder dürfen nicht raus"
    );

    let (status, again) = me(&state, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["id"], body["id"]);
    assert_eq!(
        clerk.user_fetches(),
        1,
        "Clerk wird nur beim ersten Login gefragt"
    );
    assert_eq!(clerk.jwks_fetches(), 1, "JWKS kommt danach aus dem Cache");
}

#[sqlx::test(migrations = false)]
async fn first_name_falls_back_to_email_prefix(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    clerk.add_user("user_grace", "grace@example.com", true, None);
    let (status, body) = me(&state, Some(&clerk.token("user_grace"))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["firstName"], "grace");
}

#[sqlx::test(migrations = false)]
async fn links_existing_verified_account_by_email(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    let existing = "33333333-3333-3333-3333-333333333333";
    sqlx::query(
        "INSERT INTO app_user (id, email, first_name) VALUES ($1::uuid, 'Ada@Example.com', 'Alt')",
    )
    .bind(existing)
    .execute(&state.pool)
    .await
    .unwrap();

    let (status, body) = me(&state, Some(&clerk.token("user_ada"))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["id"], existing,
        "bestehende Zeile (und damit ihre Tasks) bleibt erhalten"
    );
    assert_eq!(body["firstName"], "Alt");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM app_user")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test(migrations = false)]
async fn never_links_unverified_account(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    sqlx::query(
        "INSERT INTO app_user (id, email, first_name, email_verified)
         VALUES ('44444444-4444-4444-4444-444444444444', 'ada@example.com', 'Fremd', false)",
    )
    .execute(&state.pool)
    .await
    .unwrap();

    let (status, _) = me(&state, Some(&clerk.token("user_ada"))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let linked: Option<String> = sqlx::query_scalar("SELECT clerk_user_id FROM app_user")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(linked, None);
}

#[sqlx::test(migrations = false)]
async fn rejects_unverified_clerk_email(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    clerk.add_user("user_eve", "eve@example.com", false, Some("Eve"));
    let (status, _) = me(&state, Some(&clerk.token("user_eve"))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = false)]
async fn answers_503_when_clerk_cannot_provide_the_user(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    // `user_unknown` kennt der Mock nicht (404), das Backend darf keinen User anlegen.
    let (status, body) = me(&state, Some(&clerk.token("user_unknown"))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body["message"].is_string());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM app_user")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[sqlx::test(migrations = false)]
async fn rejects_disabled_user(pool: PgPool) {
    let (clerk, state) = setup(&pool).await;
    let token = clerk.token("user_ada");
    assert_eq!(me(&state, Some(&token)).await.0, StatusCode::OK);
    sqlx::query("UPDATE app_user SET enabled = false")
        .execute(&state.pool)
        .await
        .unwrap();
    assert_eq!(me(&state, Some(&token)).await.0, StatusCode::FORBIDDEN);
}
