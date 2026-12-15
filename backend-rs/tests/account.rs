//! Integrationstests für `/api/auth/me` (PATCH, DELETE) und die
//! Benachrichtigungs-Einstellungen. Clerk wird durch den Mock ersetzt.

mod common;

use axum::http::StatusCode;
use common::{MockClerk, app_pool, send};
use recur_backend::{AppState, db};
use serde_json::{Value, json};
use sqlx::PgPool;

struct Ctx {
    clerk: MockClerk,
    state: AppState,
    ada: String,
    grace: String,
}

async fn setup(test_pool: &PgPool) -> Ctx {
    let pool = app_pool(test_pool).await;
    db::migrate(&pool).await.unwrap();
    let clerk = MockClerk::start().await;
    clerk.add_user("user_ada", "ada@example.com", true, Some("Ada"));
    clerk.add_user("user_grace", "grace@example.com", true, Some("Grace"));
    Ctx {
        ada: clerk.token("user_ada"),
        grace: clerk.token("user_grace"),
        state: clerk.app_state(pool),
        clerk,
    }
}

async fn count(ctx: &Ctx, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(&ctx.state.pool)
        .await
        .unwrap()
}

// --- PATCH /api/auth/me ---------------------------------------------------

#[sqlx::test(migrations = false)]
async fn patch_me_replaces_profile_fields(pool: PgPool) {
    let ctx = setup(&pool).await;
    let body = json!({ "firstName": " Ada ", "lastName": "King", "avatarUrl": "https://img.example/a.png" });
    let (status, user) = send(
        &ctx.state,
        "PATCH",
        "/api/auth/me",
        Some(&ctx.ada),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{user}");
    assert_eq!(user["firstName"], "Ada");
    assert_eq!(user["lastName"], "King");
    assert_eq!(user["avatarUrl"], "https://img.example/a.png");
    assert_eq!(
        user["email"], "ada@example.com",
        "E-Mail bleibt unverändert"
    );

    // Leere/fehlende Werte löschen Nachname und Avatar; der Vorname bleibt Pflicht.
    let body = json!({ "firstName": "Ada", "lastName": "", "avatarUrl": null, "email": "evil@example.com" });
    let (_, user) = send(
        &ctx.state,
        "PATCH",
        "/api/auth/me",
        Some(&ctx.ada),
        Some(body),
    )
    .await;
    assert_eq!(
        (&user["lastName"], &user["avatarUrl"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(user["email"], "ada@example.com");

    // Grace ist davon nicht betroffen.
    let (_, grace) = send(&ctx.state, "GET", "/api/auth/me", Some(&ctx.grace), None).await;
    assert_eq!(grace["firstName"], "Grace");
}

#[sqlx::test(migrations = false)]
async fn patch_me_validates_input(pool: PgPool) {
    let ctx = setup(&pool).await;
    let cases = [
        (
            json!({ "firstName": "", "lastName": "x" }),
            "firstName=Vorname ist erforderlich",
        ),
        (json!({}), "firstName=Vorname ist erforderlich"),
        (
            json!({ "firstName": "Ada", "avatarUrl": "kein link" }),
            "avatarUrl=Ungültige URL",
        ),
        (
            json!({ "firstName": "Ada", "avatarUrl": "javascript:alert(1)" }),
            "avatarUrl=Ungültige URL",
        ),
        (
            json!({ "firstName": "x".repeat(256) }),
            "firstName=Vorname darf maximal 255 Zeichen lang sein",
        ),
        (
            json!({ "firstName": "Ada", "avatarUrl": format!("https://e.example/{}", "a".repeat(250)) }),
            "avatarUrl=Avatar-URL darf maximal 255 Zeichen lang sein",
        ),
    ];
    for (body, expected) in cases {
        let (status, error) = send(
            &ctx.state,
            "PATCH",
            "/api/auth/me",
            Some(&ctx.ada),
            Some(body.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(
            error["message"].as_str().unwrap().contains(expected),
            "{error}"
        );
    }
    // Nichts wurde gespeichert.
    let (_, user) = send(&ctx.state, "GET", "/api/auth/me", Some(&ctx.ada), None).await;
    assert_eq!(user["firstName"], "Ada");
}

// --- Notification-Settings ------------------------------------------------

#[sqlx::test(migrations = false)]
async fn notification_settings_default_then_patch_partially(pool: PgPool) {
    let ctx = setup(&pool).await;
    let path = "/api/auth/me/notification-settings";

    let (status, settings) = send(&ctx.state, "GET", path, Some(&ctx.ada), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        settings,
        json!({ "emailEnabled": true, "pushEnabled": true, "reminderLeadTime": "TWENTY_FOUR_HOURS" })
    );

    let (_, settings) = send(
        &ctx.state,
        "PATCH",
        path,
        Some(&ctx.ada),
        Some(json!({ "pushEnabled": false })),
    )
    .await;
    assert_eq!(
        settings,
        json!({ "emailEnabled": true, "pushEnabled": false, "reminderLeadTime": "TWENTY_FOUR_HOURS" })
    );

    let body = json!({ "reminderLeadTime": "ONE_HOUR", "pushEnabled": null });
    let (_, settings) = send(&ctx.state, "PATCH", path, Some(&ctx.ada), Some(body)).await;
    assert_eq!(
        settings,
        json!({ "emailEnabled": true, "pushEnabled": false, "reminderLeadTime": "ONE_HOUR" })
    );

    // Gespeichert, und ein anderer User hat seine eigenen Standardwerte.
    let (_, again) = send(&ctx.state, "GET", path, Some(&ctx.ada), None).await;
    assert_eq!(again["reminderLeadTime"], "ONE_HOUR");
    let (_, graces) = send(&ctx.state, "GET", path, Some(&ctx.grace), None).await;
    assert_eq!(graces["reminderLeadTime"], "TWENTY_FOUR_HOURS");
    assert_eq!(
        count(&ctx, "SELECT count(*) FROM notification_settings").await,
        2
    );
}

#[sqlx::test(migrations = false)]
async fn notification_settings_reject_invalid_values_and_anonymous(pool: PgPool) {
    let ctx = setup(&pool).await;
    let path = "/api/auth/me/notification-settings";
    let (status, _) = send(
        &ctx.state,
        "PATCH",
        path,
        Some(&ctx.ada),
        Some(json!({ "reminderLeadTime": "NEVER" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        send(&ctx.state, "GET", path, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

// --- DELETE /api/auth/me --------------------------------------------------

/// Legt für `user_id` Tasks samt Kindzeilen und Einstellungen an.
async fn seed_user_data(ctx: &Ctx, token: &str) {
    let body = json!({
        "name": "Lesen", "category": "PERSONAL", "frequency": "DAILY",
        "description": "d", "dateUntil": "2099-01-01T00:00:00Z",
    });
    let (_, task) = send(&ctx.state, "POST", "/api/task", Some(token), Some(body)).await;
    let id = task["id"].as_str().unwrap();
    let today = chrono::Utc::now().date_naive();
    send(
        &ctx.state,
        "PUT",
        &format!("/api/task/{id}/completions/{today}"),
        Some(token),
        None,
    )
    .await;
    send(
        &ctx.state,
        "PUT",
        &format!("/api/task/{id}/reminder-lead-time"),
        Some(token),
        Some(json!({ "reminderLeadTime": "ONE_HOUR" })),
    )
    .await;
    send(
        &ctx.state,
        "PATCH",
        "/api/auth/me/notification-settings",
        Some(token),
        Some(json!({ "pushEnabled": false })),
    )
    .await;
    sqlx::query("INSERT INTO notification_log (id, task_id, recipient_id, type) VALUES (gen_random_uuid(), $1::uuid, (SELECT user_id FROM task WHERE id = $1::uuid), 'REMINDER')")
        .bind(id)
        .execute(&ctx.state.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO push_subscription (id, user_id, endpoint, p256dh_key, auth_key) VALUES (gen_random_uuid(), (SELECT user_id FROM task WHERE id = $1::uuid), $2, 'k', 'a')")
        .bind(id)
        .bind(format!("https://push.example/{token}"))
        .execute(&ctx.state.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = false)]
async fn delete_me_removes_everything_of_the_user_and_the_clerk_user(pool: PgPool) {
    let ctx = setup(&pool).await;
    seed_user_data(&ctx, &ctx.ada).await;
    seed_user_data(&ctx, &ctx.grace).await;

    let (status, body) = send(&ctx.state, "DELETE", "/api/auth/me", Some(&ctx.ada), None).await;
    assert_eq!((status, body), (StatusCode::NO_CONTENT, Value::Null));
    assert_eq!(ctx.clerk.deleted_users(), ["user_ada"]);

    // Von Ada ist nichts übrig, von Grace alles.
    for (sql, expected) in [
        ("SELECT count(*) FROM app_user", 1),
        ("SELECT count(*) FROM task", 1),
        ("SELECT count(*) FROM task_completion", 1),
        ("SELECT count(*) FROM task_reminder_override", 1),
        ("SELECT count(*) FROM notification_settings", 1),
        ("SELECT count(*) FROM notification_log", 1),
        ("SELECT count(*) FROM push_subscription", 1),
    ] {
        assert_eq!(count(&ctx, sql).await, expected, "{sql}");
    }
    let (status, tasks) = send(&ctx.state, "GET", "/api/task", Some(&ctx.grace), None).await;
    assert_eq!(
        (status, tasks.as_array().unwrap().len()),
        (StatusCode::OK, 1)
    );
}

#[sqlx::test(migrations = false)]
async fn delete_me_answers_503_when_clerk_fails_and_a_retry_finishes_the_job(pool: PgPool) {
    let ctx = setup(&pool).await;
    seed_user_data(&ctx, &ctx.ada).await;

    ctx.clerk.fail_deletes(true);
    let (status, body) = send(&ctx.state, "DELETE", "/api/auth/me", Some(&ctx.ada), None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body["message"].as_str().unwrap().contains("gelöscht"));
    assert_eq!(
        count(&ctx, "SELECT count(*) FROM task").await,
        0,
        "die Daten sind trotzdem weg"
    );
    assert!(ctx.clerk.deleted_users().is_empty());

    // Retry: Das Token gilt noch, der leere User wird neu angelegt und samt Clerk-User gelöscht.
    ctx.clerk.fail_deletes(false);
    let (status, _) = send(&ctx.state, "DELETE", "/api/auth/me", Some(&ctx.ada), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(ctx.clerk.deleted_users(), ["user_ada"]);
    assert_eq!(count(&ctx, "SELECT count(*) FROM app_user").await, 0);
}
