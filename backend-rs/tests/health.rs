//! Integrationstests für `GET /api/health`.

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

/// Ruft `/api/health` direkt am Router auf (`oneshot`, ohne Server und Port)
/// und gibt Status und Body zurück.
async fn get_health(pool: PgPool) -> (StatusCode, String) {
    let response = recur_backend::app(pool)
        .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

// `sqlx::test` legt pro Test eine eigene leere DB an und gibt einen Pool darauf.
#[sqlx::test(migrations = false)]
async fn health_returns_up(pool: PgPool) {
    let (status, body) = get_health(pool).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, r#"{"status":"UP"}"#);
}

#[sqlx::test(migrations = false)]
async fn health_returns_down_when_db_is_unreachable(pool: PgPool) {
    pool.close().await;
    let (status, body) = get_health(pool).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, r#"{"status":"DOWN"}"#);
}
