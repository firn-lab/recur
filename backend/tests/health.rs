//! Integrationstests für `GET /api/health`.

mod common;

use axum::http::StatusCode;
use common::{MockClerk, app_pool, get_json};
use serde_json::json;
use sqlx::PgPool;

// `sqlx::test` legt pro Test eine eigene leere DB an und gibt einen Pool darauf.
#[sqlx::test(migrations = false)]
async fn health_returns_up(pool: PgPool) {
    let state = MockClerk::start().await.app_state(app_pool(&pool).await);
    let (status, body) = get_json(&state, "/api/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "UP" }));
}

#[sqlx::test(migrations = false)]
async fn health_returns_down_when_db_is_unreachable(pool: PgPool) {
    let app_pool = app_pool(&pool).await;
    app_pool.close().await;
    let state = MockClerk::start().await.app_state(app_pool);
    let (status, body) = get_json(&state, "/api/health", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, json!({ "status": "DOWN" }));
}
