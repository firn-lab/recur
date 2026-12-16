//! Integrationstests für `/api/task`. Auth läuft über den Mock-Clerk, die DB ist
//! pro Test eine frische, migrierte Datenbank.

mod common;

use axum::http::StatusCode;
use chrono::{Duration, Utc};
use common::{MockClerk, app_pool, send};
use ritmo_backend::{AppState, db};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Zwei User (Ada und Grace) mit je einem Token.
struct Ctx {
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
    }
}

fn new_task(frequency: &str) -> Value {
    json!({
        "name": "Lesen",
        "category": "PERSONAL",
        "frequency": frequency,
        "description": "Jeden Tag lesen",
        "dateUntil": (Utc::now() + Duration::days(10)).to_rfc3339(),
    })
}

/// Legt einen Task an und gibt seine ID zurück.
async fn create(ctx: &Ctx, token: &str, body: Value) -> String {
    let (status, task) = send(&ctx.state, "POST", "/api/task", Some(token), Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{task}");
    task["id"].as_str().unwrap().to_string()
}

/// Verschiebt die Erstellung in die Vergangenheit, damit mehrere Tage abhakbar sind.
async fn backdate(ctx: &Ctx, id: &str, days: i32) {
    sqlx::query("UPDATE task SET date_created = date_created - make_interval(days => $2) WHERE id = $1::uuid")
        .bind(id)
        .bind(days)
        .execute(&ctx.state.pool)
        .await
        .unwrap();
}

fn day(offset: i64) -> String {
    (Utc::now().date_naive() + Duration::days(offset)).to_string()
}

#[sqlx::test(migrations = false)]
async fn requires_authentication(pool: PgPool) {
    let ctx = setup(&pool).await;
    for (method, path) in [
        ("GET", "/api/task"),
        ("POST", "/api/task"),
        ("DELETE", "/api/task"),
    ] {
        let (status, _) = send(&ctx.state, method, path, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[sqlx::test(migrations = false)]
async fn create_returns_201_with_spring_compatible_shape(pool: PgPool) {
    let ctx = setup(&pool).await;
    let (status, task) = send(
        &ctx.state,
        "POST",
        "/api/task",
        Some(&ctx.ada),
        Some(new_task("DAILY")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(task["name"], "Lesen");
    assert_eq!(task["category"], "PERSONAL");
    assert_eq!(task["frequency"], "DAILY");
    assert_eq!(task["progress"], 0.0);
    assert_eq!(task["amountDid"], 0);
    assert_eq!(task["completions"], json!([]));
    assert_eq!(task["isFavorite"], false);
    assert_eq!(task["isArchived"], false);
    assert_eq!(task["daysInSpan"], 9, "10 Tage minus angebrochener Tag");
    // Gruppenfelder bleiben für die JSON-Kompatibilität vorhanden, aber leer.
    assert_eq!(task["project"], Value::Null);
    assert_eq!(task["completedBy"], Value::Null);
    assert_eq!(task["assignedMembers"], json!([]));
    assert_eq!(task["archivedBy"], json!([]));
    assert!(task["dateCreated"].is_string() && task["updatedAt"].is_string());

    let (status, list) = send(&ctx.state, "GET", "/api/task", Some(&ctx.ada), None).await;
    assert_eq!(
        (status, list.as_array().unwrap().len()),
        (StatusCode::OK, 1)
    );
    let id = task["id"].as_str().unwrap();
    let (status, one) = send(
        &ctx.state,
        "GET",
        &format!("/api/task/{id}"),
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!((status, &one["id"]), (StatusCode::OK, &task["id"]));
}

#[sqlx::test(migrations = false)]
async fn create_validates_input(pool: PgPool) {
    let ctx = setup(&pool).await;
    let (status, body) = send(
        &ctx.state,
        "POST",
        "/api/task",
        Some(&ctx.ada),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("name=Name ist erforderlich")
    );

    let bad_enum = json!({ "name": "Lesen", "frequency": "HOURLY" });
    let (status, _) = send(
        &ctx.state,
        "POST",
        "/api/task",
        Some(&ctx.ada),
        Some(bad_enum),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = send(
        &ctx.state,
        "GET",
        "/api/task/kein-uuid",
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = false)]
async fn users_only_see_their_own_tasks(pool: PgPool) {
    let ctx = setup(&pool).await;
    let id = create(&ctx, &ctx.ada, new_task("DAILY")).await;

    let (_, list) = send(&ctx.state, "GET", "/api/task", Some(&ctx.grace), None).await;
    assert_eq!(list, json!([]));
    for (method, path, body) in [
        ("GET", format!("/api/task/{id}"), None),
        (
            "PATCH",
            format!("/api/task/{id}"),
            Some(json!({ "name": "Hack" })),
        ),
        ("DELETE", format!("/api/task/{id}"), None),
        (
            "PUT",
            format!("/api/task/{id}/completions/{}", day(0)),
            None,
        ),
        (
            "PUT",
            format!("/api/task/{id}/reminder-lead-time"),
            Some(json!({ "reminderLeadTime": "ONE_HOUR" })),
        ),
    ] {
        let (status, _) = send(&ctx.state, method, &path, Some(&ctx.grace), body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
    // Und Adas Task ist unverändert.
    let (_, task) = send(
        &ctx.state,
        "GET",
        &format!("/api/task/{id}"),
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!(task["name"], "Lesen");
}

#[sqlx::test(migrations = false)]
async fn completions_drive_the_progress(pool: PgPool) {
    let ctx = setup(&pool).await;
    let id = create(&ctx, &ctx.ada, new_task("DAILY")).await;
    backdate(&ctx, &id, 3).await; // erstellt vor 3 Tagen, Spanne = 12 Tage

    let put = |date: String| {
        let (state, token, path) = (
            &ctx.state,
            &ctx.ada,
            format!("/api/task/{id}/completions/{date}"),
        );
        async move { send(state, "PUT", &path, Some(token), None).await }
    };

    let (status, task) = put(day(0)).await;
    assert_eq!(status, StatusCode::OK, "{task}");
    assert_eq!(task["amountDid"], 1);
    assert_eq!(task["completions"], json!([day(0)]));
    let expected = 100.0 / task["daysInSpan"].as_f64().unwrap();
    assert!((task["progress"].as_f64().unwrap() - expected).abs() < 1e-9);
    assert_eq!(task["lastAmountDidAt"], format!("{}T00:00:00Z", day(0)));

    // Erneut abhaken ändert nichts.
    let (_, again) = put(day(0)).await;
    assert_eq!(again["amountDid"], 1);

    // Ein weiterer Tag und ein Tag vor der Erstellung.
    assert_eq!(put(day(-1)).await.1["amountDid"], 2);
    let (status, body) = put(day(-4)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["message"],
        "Das Datum liegt vor der Erstellung dieser Aufgabe"
    );
    let (status, body) = put(day(1)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["message"],
        "Ein Tag in der Zukunft kann nicht abgehakt werden"
    );

    // Rückgängig.
    let (status, task) = send(
        &ctx.state,
        "DELETE",
        &format!("/api/task/{id}/completions/{}", day(-1)),
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!((status, &task["amountDid"]), (StatusCode::OK, &json!(1)));
}

#[sqlx::test(migrations = false)]
async fn only_one_completion_per_interval_and_once_only_one_in_total(pool: PgPool) {
    let ctx = setup(&pool).await;
    let weekly = create(&ctx, &ctx.ada, new_task("WEEKLY")).await;
    backdate(&ctx, &weekly, 6).await; // heute und die letzten 6 Tage liegen im selben 7-Tage-Intervall
    let path = |date: String| format!("/api/task/{weekly}/completions/{date}");
    assert_eq!(
        send(&ctx.state, "PUT", &path(day(0)), Some(&ctx.ada), None)
            .await
            .0,
        StatusCode::OK
    );
    let (status, body) = send(&ctx.state, "PUT", &path(day(-1)), Some(&ctx.ada), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["message"],
        "Für dieses Frequenz-Intervall wurde bereits ein Tag abgehakt"
    );

    let once = create(&ctx, &ctx.ada, new_task("ONCE")).await;
    backdate(&ctx, &once, 5).await;
    let path = |date: String| format!("/api/task/{once}/completions/{date}");
    let (_, task) = send(&ctx.state, "PUT", &path(day(0)), Some(&ctx.ada), None).await;
    assert_eq!(task["progress"], 100.0);
    let (status, body) = send(&ctx.state, "PUT", &path(day(-1)), Some(&ctx.ada), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["message"],
        "Dieser Task wurde bereits als erledigt markiert"
    );
}

#[sqlx::test(migrations = false)]
async fn patch_updates_partially_and_filters_work(pool: PgPool) {
    let ctx = setup(&pool).await;
    let id = create(&ctx, &ctx.ada, new_task("DAILY")).await;
    let other = create(&ctx, &ctx.ada, new_task("DAILY")).await;
    let path = format!("/api/task/{id}");

    let (status, task) = send(
        &ctx.state,
        "PATCH",
        &path,
        Some(&ctx.ada),
        Some(json!({ "name": "Neu", "isFavorite": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (task["name"].as_str(), task["description"].as_str()),
        (Some("Neu"), Some("Jeden Tag lesen"))
    );
    assert_eq!(task["isFavorite"], true);

    let (status, body) = send(
        &ctx.state,
        "PATCH",
        &path,
        Some(&ctx.ada),
        Some(json!({ "name": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["message"].as_str().unwrap().starts_with("{name="));

    // Query-Parameter setzen die Flags und haben Vorrang.
    let (_, task) = send(
        &ctx.state,
        "PATCH",
        &format!("{path}?archived=true&favorite=false"),
        Some(&ctx.ada),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        (&task["isArchived"], &task["isFavorite"]),
        (&json!(true), &json!(false))
    );

    let names = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let (_, archived) = send(
        &ctx.state,
        "GET",
        "/api/task?archived=true",
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!(names(&archived), std::slice::from_ref(&id));
    let (_, all) = send(&ctx.state, "GET", "/api/task", Some(&ctx.ada), None).await;
    assert_eq!(names(&all).len(), 2);
    send(
        &ctx.state,
        "PATCH",
        &format!("/api/task/{other}?favorite=true"),
        Some(&ctx.ada),
        Some(json!({})),
    )
    .await;
    let (_, favorites) = send(
        &ctx.state,
        "GET",
        "/api/task?favorite=true",
        Some(&ctx.ada),
        None,
    )
    .await;
    assert_eq!(names(&favorites), std::slice::from_ref(&other));
}

#[sqlx::test(migrations = false)]
async fn reset_progress_and_archived_tasks_are_read_only(pool: PgPool) {
    let ctx = setup(&pool).await;
    let id = create(&ctx, &ctx.ada, new_task("DAILY")).await;
    let completion = format!("/api/task/{id}/completions/{}", day(0));
    send(&ctx.state, "PUT", &completion, Some(&ctx.ada), None).await;

    let (status, task) = send(
        &ctx.state,
        "PATCH",
        &format!("/api/task/{id}?resetProgress=true"),
        Some(&ctx.ada),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        (status, &task["amountDid"], &task["completions"]),
        (StatusCode::OK, &json!(0), &json!([]))
    );

    send(
        &ctx.state,
        "PATCH",
        &format!("/api/task/{id}?archived=true"),
        Some(&ctx.ada),
        Some(json!({})),
    )
    .await;
    let expected = "Archivierte Aufgaben können nicht mehr bearbeitet werden";
    for (method, path) in [
        ("PUT", completion.clone()),
        ("DELETE", completion),
        ("PATCH", format!("/api/task/{id}?resetProgress=true")),
    ] {
        let body = (method == "PATCH").then(|| json!({}));
        let (status, error) = send(&ctx.state, method, &path, Some(&ctx.ada), body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{method}");
        assert_eq!(error["message"], expected);
    }
}

#[sqlx::test(migrations = false)]
async fn reminder_override_can_be_set_changed_and_cleared(pool: PgPool) {
    let ctx = setup(&pool).await;
    let id = create(&ctx, &ctx.ada, new_task("DAILY")).await;
    let path = format!("/api/task/{id}/reminder-lead-time");
    let put = |body: Value| {
        let (state, token, path) = (&ctx.state, &ctx.ada, path.clone());
        async move { send(state, "PUT", &path, Some(token), Some(body)).await }
    };

    let (status, task) = put(json!({ "reminderLeadTime": "ONE_HOUR" })).await;
    assert_eq!(
        (status, &task["reminderLeadTime"]),
        (StatusCode::OK, &json!("ONE_HOUR"))
    );
    assert_eq!(
        put(json!({ "reminderLeadTime": "THREE_DAYS" })).await.1["reminderLeadTime"],
        "THREE_DAYS"
    );

    // Der Override steht danach auch in jeder anderen Antwort.
    let (_, listed) = send(&ctx.state, "GET", "/api/task", Some(&ctx.ada), None).await;
    assert_eq!(listed[0]["reminderLeadTime"], "THREE_DAYS");
    // Und bei Grace gibt es keinen.
    let (_, graces) = send(&ctx.state, "GET", "/api/task", Some(&ctx.grace), None).await;
    assert_eq!(graces, json!([]));

    assert_eq!(
        put(json!({ "reminderLeadTime": null })).await.1["reminderLeadTime"],
        Value::Null
    );
    assert_eq!(
        put(json!({ "reminderLeadTime": "NEVER" })).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[sqlx::test(migrations = false)]
async fn delete_requires_archived_and_cleans_up_children(pool: PgPool) {
    let ctx = setup(&pool).await;
    let id = create(&ctx, &ctx.ada, new_task("DAILY")).await;
    let other = create(&ctx, &ctx.ada, new_task("DAILY")).await;
    let graces = create(&ctx, &ctx.grace, new_task("DAILY")).await;
    send(
        &ctx.state,
        "PUT",
        &format!("/api/task/{id}/completions/{}", day(0)),
        Some(&ctx.ada),
        None,
    )
    .await;
    send(
        &ctx.state,
        "PUT",
        &format!("/api/task/{id}/reminder-lead-time"),
        Some(&ctx.ada),
        Some(json!({ "reminderLeadTime": "ONE_HOUR" })),
    )
    .await;
    sqlx::query("INSERT INTO notification_log (id, task_id, recipient_id, type) SELECT gen_random_uuid(), $1::uuid, user_id, 'REMINDER' FROM task WHERE id = $1::uuid")
        .bind(&id)
        .execute(&ctx.state.pool)
        .await
        .unwrap();

    let path = format!("/api/task/{id}");
    assert_eq!(
        send(&ctx.state, "DELETE", &path, Some(&ctx.ada), None)
            .await
            .0,
        StatusCode::FORBIDDEN
    );

    send(
        &ctx.state,
        "PATCH",
        &format!("{path}?archived=true"),
        Some(&ctx.ada),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        send(&ctx.state, "DELETE", &path, Some(&ctx.ada), None)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        send(&ctx.state, "GET", &path, Some(&ctx.ada), None).await.0,
        StatusCode::NOT_FOUND
    );
    for (table, sql) in [
        ("task_completion", "SELECT count(*) FROM task_completion"),
        (
            "task_reminder_override",
            "SELECT count(*) FROM task_reminder_override",
        ),
        ("notification_log", "SELECT count(*) FROM notification_log"),
    ] {
        let count: i64 = sqlx::query_scalar(sql)
            .fetch_one(&ctx.state.pool)
            .await
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }

    // Alle eigenen löschen, Grace' Task bleibt.
    assert_eq!(
        send(&ctx.state, "DELETE", "/api/task", Some(&ctx.ada), None)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        send(
            &ctx.state,
            "GET",
            &format!("/api/task/{other}"),
            Some(&ctx.ada),
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(
            &ctx.state,
            "GET",
            &format!("/api/task/{graces}"),
            Some(&ctx.grace),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
}
