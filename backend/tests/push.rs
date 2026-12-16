//! Integrationstests für Web-Push: Subscription-Endpunkte und Erinnerungen.
//! Clerk und der Push-Dienst werden durch lokale Mocks ersetzt.

mod common;

use axum::http::StatusCode;
use chrono::{DateTime, Duration, TimeZone, Utc};
use common::{Device, MockClerk, MockPush, app_pool, push_service, send};
use ritmo_backend::{AppState, db, push::EndpointPolicy, reminders};
use serde_json::{Value, json};
use sqlx::PgPool;
use web_push_native::decrypt;

struct Ctx {
    state: AppState,
    push: MockPush,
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
        state: clerk.app_state_with_push(pool, push_service(EndpointPolicy::AnyForTests)),
        push: MockPush::start().await,
    }
}

/// Fälligkeit aller Test-Tasks.
fn due_at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 10, 12, 0, 0).unwrap()
}

async fn subscribe(ctx: &Ctx, token: &str, device: &Device, endpoint_name: &str) -> StatusCode {
    let body = device.subscription(&ctx.push.endpoint(endpoint_name));
    send(
        &ctx.state,
        "POST",
        "/api/push/subscriptions",
        Some(token),
        Some(body),
    )
    .await
    .0
}

/// Legt einen Task an, der um `due_at()` fällig ist.
async fn create_task(ctx: &Ctx, token: &str, start_time: Option<DateTime<Utc>>) -> String {
    let mut body = json!({
        "name": "Lesen", "category": "PERSONAL", "frequency": "DAILY",
        "description": "d", "dateUntil": due_at().to_rfc3339(),
    });
    if let Some(start) = start_time {
        body["startTime"] = json!(start.to_rfc3339());
    }
    let (status, task) = send(&ctx.state, "POST", "/api/task", Some(token), Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{task}");
    task["id"].as_str().unwrap().to_string()
}

async fn logged(ctx: &Ctx) -> Vec<String> {
    sqlx::query_scalar("SELECT type FROM notification_log ORDER BY type")
        .fetch_all(&ctx.state.pool)
        .await
        .unwrap()
}

async fn subscription_count(ctx: &Ctx) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM push_subscription")
        .fetch_one(&ctx.state.pool)
        .await
        .unwrap()
}

// --- Endpunkte ------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn vapid_public_key_is_served_to_logged_in_users(pool: PgPool) {
    let ctx = setup(&pool).await;
    let (status, body) = send(
        &ctx.state,
        "GET",
        "/api/push/vapid-public-key",
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["publicKey"].as_str().unwrap().len(),
        87,
        "65 Byte als base64url"
    );

    let anonymous = send(&ctx.state, "GET", "/api/push/vapid-public-key", None, None).await;
    assert_eq!(anonymous.0, StatusCode::UNAUTHORIZED);

    // Ohne Keys: leerer Text, und Anmelden ist nicht möglich.
    let unconfigured = AppState {
        push: None,
        ..ctx.state.clone()
    };
    let (_, body) = send(
        &unconfigured,
        "GET",
        "/api/push/vapid-public-key",
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!(body["publicKey"], "");
    let device = Device::new(1);
    let body = device.subscription(&ctx.push.endpoint("a"));
    let (status, _) = send(
        &unconfigured,
        "POST",
        "/api/push/subscriptions",
        Some(&ctx.ada),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[sqlx::test(migrations = false)]
async fn subscribe_validates_input(pool: PgPool) {
    let ctx = setup(&pool).await;
    let device = Device::new(1);
    let url = "/api/push/subscriptions";
    let cases = [
        (json!({}), "endpoint=Endpoint ist erforderlich"),
        (
            json!({ "endpoint": ctx.push.endpoint("a") }),
            "keys=Schlüssel sind erforderlich",
        ),
        (
            json!({ "endpoint": ctx.push.endpoint("a"), "keys": { "p256dh": "kaputt", "auth": device.auth_b64() } }),
            "keys=Ungültiger p256dh-Schlüssel",
        ),
        (
            json!({ "endpoint": ctx.push.endpoint("a"), "keys": { "p256dh": device.p256dh(), "auth": "kurz" } }),
            "keys=Ungültiger auth-Schlüssel",
        ),
        (
            json!({ "endpoint": "x".repeat(1025), "keys": { "p256dh": device.p256dh(), "auth": device.auth_b64() } }),
            "endpoint=Endpoint ist zu lang",
        ),
    ];
    for (body, expected) in cases {
        let (status, error) =
            send(&ctx.state, "POST", url, Some(&ctx.ada), Some(body.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(
            error["message"].as_str().unwrap().contains(expected),
            "{error}"
        );
    }
    assert_eq!(subscription_count(&ctx).await, 0);
}

#[sqlx::test(migrations = false)]
async fn subscribe_rejects_unknown_push_services_in_production_mode(pool: PgPool) {
    let ctx = setup(&pool).await;
    let strict = AppState {
        push: Some(push_service(EndpointPolicy::KnownServices)),
        ..ctx.state.clone()
    };
    let device = Device::new(1);
    for endpoint in [
        "https://localhost:8080/api/auth/me",
        "http://fcm.googleapis.com/fcm/send/x",
        "https://evil.example/fcm.googleapis.com",
    ] {
        let (status, error) = send(
            &strict,
            "POST",
            "/api/push/subscriptions",
            Some(&ctx.ada),
            Some(device.subscription(endpoint)),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{endpoint}");
        assert!(
            error["message"].as_str().unwrap().contains("endpoint="),
            "{error}"
        );
    }
    let ok = device.subscription("https://fcm.googleapis.com/fcm/send/abc");
    let (status, _) = send(
        &strict,
        "POST",
        "/api/push/subscriptions",
        Some(&ctx.ada),
        Some(ok),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

#[sqlx::test(migrations = false)]
async fn subscribe_is_idempotent_and_moves_ownership(pool: PgPool) {
    let ctx = setup(&pool).await;
    let device = Device::new(1);
    assert_eq!(
        subscribe(&ctx, &ctx.ada, &device, "a").await,
        StatusCode::CREATED
    );
    assert_eq!(
        subscribe(&ctx, &ctx.ada, &device, "a").await,
        StatusCode::CREATED
    );
    assert_eq!(subscription_count(&ctx).await, 1);

    // Derselbe Browser, anderer User: Die Subscription geht an Grace über.
    assert_eq!(
        subscribe(&ctx, &ctx.grace, &device, "a").await,
        StatusCode::CREATED
    );
    let owner: String = sqlx::query_scalar(
        "SELECT u.first_name FROM push_subscription p JOIN app_user u ON u.id = p.user_id",
    )
    .fetch_one(&ctx.state.pool)
    .await
    .unwrap();
    assert_eq!(
        (subscription_count(&ctx).await, owner.as_str()),
        (1, "Grace")
    );
}

#[sqlx::test(migrations = false)]
async fn unsubscribe_only_removes_own_subscriptions(pool: PgPool) {
    let ctx = setup(&pool).await;
    let device = Device::new(1);
    subscribe(&ctx, &ctx.ada, &device, "a").await;
    let path = format!(
        "/api/push/subscriptions?endpoint={}",
        ctx.push.endpoint("a")
    );

    // Grace löscht Adas Subscription nicht, bekommt aber dieselbe Antwort.
    assert_eq!(
        send(&ctx.state, "DELETE", &path, Some(&ctx.grace), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(subscription_count(&ctx).await, 1);
    assert_eq!(
        send(&ctx.state, "DELETE", &path, Some(&ctx.ada), None)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(subscription_count(&ctx).await, 0);
    assert_eq!(
        send(
            &ctx.state,
            "DELETE",
            "/api/push/subscriptions",
            Some(&ctx.ada),
            None
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
}

// --- Erinnerungen ---------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn reminder_is_pushed_once_encrypted_and_logged(pool: PgPool) {
    let ctx = setup(&pool).await;
    let device = Device::new(7);
    subscribe(&ctx, &ctx.ada, &device, "ok").await;
    create_task(&ctx, &ctx.ada, None).await;

    // Standard-Vorlauf 24 h: Eine Minute davor passiert nichts.
    let too_early = due_at() - Duration::hours(24) - Duration::minutes(1);
    let summary = reminders::run_once(&ctx.state, too_early).await.unwrap();
    assert_eq!((summary.logged, ctx.push.received().len()), (0, 0));

    let now = due_at() - Duration::hours(24);
    let summary = reminders::run_once(&ctx.state, now).await.unwrap();
    assert_eq!((summary.logged, summary.delivered), (1, 1));
    assert_eq!(logged(&ctx).await, ["REMINDER"]);

    let received = ctx.push.received();
    assert_eq!(received.len(), 1);
    assert!(
        received[0].authorization.starts_with("vapid t="),
        "{}",
        received[0].authorization
    );
    assert_eq!(received[0].content_encoding, "aes128gcm");
    assert!(!received[0].ttl.is_empty());
    // Der Browser kann die Nachricht entschlüsseln: Titel und Text wie in Spring.
    let plain = decrypt(received[0].body.clone(), &device.secret, &device.auth).unwrap();
    let message: Value = serde_json::from_slice(&plain).unwrap();
    assert_eq!(
        message,
        json!({ "title": "Bald fällig", "body": "\"Lesen\" ist bald fällig." })
    );

    // Zweiter Lauf: nichts mehr (Dedup über notification_log).
    let again = reminders::run_once(&ctx.state, now + Duration::minutes(15))
        .await
        .unwrap();
    assert_eq!((again.logged, ctx.push.received().len()), (0, 1));
}

#[sqlx::test(migrations = false)]
async fn overdue_follows_the_reminder_with_the_right_threshold(pool: PgPool) {
    let ctx = setup(&pool).await;
    subscribe(&ctx, &ctx.ada, &Device::new(7), "ok").await;
    let timed = create_task(&ctx, &ctx.ada, Some(due_at() - Duration::hours(2))).await;
    let all_day = create_task(&ctx, &ctx.ada, None).await;
    assert_ne!(timed, all_day);

    // Reminder für beide.
    reminders::run_once(&ctx.state, due_at() - Duration::hours(1))
        .await
        .unwrap();
    assert_eq!(logged(&ctx).await, ["REMINDER", "REMINDER"]);

    // 1 h nach der Fälligkeit: nur der Task mit Startzeit ist überfällig.
    let summary = reminders::run_once(&ctx.state, due_at() + Duration::hours(1))
        .await
        .unwrap();
    assert_eq!(summary.logged, 1);
    // 1 Tag danach auch der andere.
    let summary = reminders::run_once(&ctx.state, due_at() + Duration::days(1))
        .await
        .unwrap();
    assert_eq!(summary.logged, 1);
    assert_eq!(
        logged(&ctx)
            .await
            .iter()
            .filter(|t| *t == "OVERDUE")
            .count(),
        2
    );

    let titles: Vec<String> = ctx.push.received().iter().map(|r| r.path.clone()).collect();
    assert_eq!(titles.len(), 4);
}

#[sqlx::test(migrations = false)]
async fn task_override_and_account_setting_decide_the_lead_time(pool: PgPool) {
    let ctx = setup(&pool).await;
    subscribe(&ctx, &ctx.ada, &Device::new(7), "ok").await;
    let task = create_task(&ctx, &ctx.ada, None).await;

    // Konto: 1 Stunde. Zwei Stunden vorher passiert nichts.
    send(
        &ctx.state,
        "PATCH",
        "/api/auth/me/notification-settings",
        Some(&ctx.ada),
        Some(json!({ "reminderLeadTime": "ONE_HOUR" })),
    )
    .await;
    let two_hours_before = due_at() - Duration::hours(2);
    assert_eq!(
        reminders::run_once(&ctx.state, two_hours_before)
            .await
            .unwrap()
            .logged,
        0
    );

    // Override am Task: 3 Tage hat Vorrang vor der Kontoeinstellung.
    send(
        &ctx.state,
        "PUT",
        &format!("/api/task/{task}/reminder-lead-time"),
        Some(&ctx.ada),
        Some(json!({ "reminderLeadTime": "THREE_DAYS" })),
    )
    .await;
    assert_eq!(
        reminders::run_once(&ctx.state, two_hours_before)
            .await
            .unwrap()
            .logged,
        1
    );
}

#[sqlx::test(migrations = false)]
async fn push_disabled_users_are_logged_but_not_pushed(pool: PgPool) {
    let ctx = setup(&pool).await;
    subscribe(&ctx, &ctx.ada, &Device::new(7), "ok").await;
    create_task(&ctx, &ctx.ada, None).await;
    send(
        &ctx.state,
        "PATCH",
        "/api/auth/me/notification-settings",
        Some(&ctx.ada),
        Some(json!({ "pushEnabled": false })),
    )
    .await;

    let summary = reminders::run_once(&ctx.state, due_at()).await.unwrap();
    assert_eq!(
        (summary.logged, summary.delivered, ctx.push.received().len()),
        (1, 0, 0)
    );
    assert_eq!(logged(&ctx).await, ["REMINDER"]);
}

#[sqlx::test(migrations = false)]
async fn archived_tasks_and_disabled_accounts_are_skipped(pool: PgPool) {
    let ctx = setup(&pool).await;
    subscribe(&ctx, &ctx.ada, &Device::new(7), "ok").await;
    subscribe(&ctx, &ctx.grace, &Device::new(9), "ok2").await;
    let archived = create_task(&ctx, &ctx.ada, None).await;
    create_task(&ctx, &ctx.grace, None).await;
    send(
        &ctx.state,
        "PATCH",
        &format!("/api/task/{archived}?archived=true"),
        Some(&ctx.ada),
        Some(json!({})),
    )
    .await;
    sqlx::query("UPDATE app_user SET enabled = false WHERE first_name = 'Grace'")
        .execute(&ctx.state.pool)
        .await
        .unwrap();

    let summary = reminders::run_once(&ctx.state, due_at() + Duration::days(2))
        .await
        .unwrap();
    assert_eq!((summary.logged, ctx.push.received().len()), (0, 0));
}

#[sqlx::test(migrations = false)]
async fn revoked_subscriptions_are_removed_and_failures_do_not_stop_the_run(pool: PgPool) {
    let ctx = setup(&pool).await;
    let device = Device::new(7);
    subscribe(&ctx, &ctx.ada, &device, "gone").await; // 410
    subscribe(&ctx, &ctx.ada, &Device::new(8), "fail").await; // 500
    subscribe(&ctx, &ctx.ada, &Device::new(9), "ok").await; // 201
    create_task(&ctx, &ctx.ada, None).await;

    let summary = reminders::run_once(&ctx.state, due_at()).await.unwrap();
    assert_eq!((summary.logged, summary.delivered), (1, 1));
    assert_eq!(
        ctx.push.received().len(),
        3,
        "alle drei Geräte wurden versucht"
    );
    // Nur die widerrufene (410) wurde gelöscht, die fehlgeschlagene (500) bleibt.
    assert_eq!(subscription_count(&ctx).await, 2);
    let gone: i64 =
        sqlx::query_scalar("SELECT count(*) FROM push_subscription WHERE endpoint LIKE '%/gone'")
            .fetch_one(&ctx.state.pool)
            .await
            .unwrap();
    assert_eq!(gone, 0);
}

#[sqlx::test(migrations = false)]
async fn only_one_instance_runs_at_a_time(pool: PgPool) {
    let ctx = setup(&pool).await;
    subscribe(&ctx, &ctx.ada, &Device::new(7), "ok").await;
    create_task(&ctx, &ctx.ada, None).await;

    // Eine «andere Instanz» hält den Lock auf ihrer Verbindung.
    let mut other = ctx.state.pool.acquire().await.unwrap();
    let got: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
        .bind(0x0052_4543_5552_i64)
        .fetch_one(&mut *other)
        .await
        .unwrap();
    assert!(got);

    let skipped = reminders::run_once(&ctx.state, due_at()).await.unwrap();
    assert!(skipped.skipped);
    assert_eq!(
        (logged(&ctx).await.len(), ctx.push.received().len()),
        (0, 0)
    );

    // Sobald der Lock frei ist, läuft der nächste Lauf normal.
    sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(0x0052_4543_5552_i64)
        .execute(&mut *other)
        .await
        .unwrap();
    drop(other);
    let summary = reminders::run_once(&ctx.state, due_at()).await.unwrap();
    assert_eq!((summary.skipped, summary.logged), (false, 1));
}
