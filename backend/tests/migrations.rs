//! Tests für `migrations/0001_baseline.sql`: Sie muss sowohl auf einer leeren DB
//! als auch auf dem bestehenden Hibernate-Schema laufen.

mod common;

use axum::http::StatusCode;
use common::{MockClerk, app_pool, send};
use serde_json::json;
use sqlx::{PgPool, Row, raw_sql};

/// Die Tabellen, die die Baseline für den MVP anlegt.
const MVP_TABLES: [&str; 7] = [
    "app_user",
    "task",
    "task_completion",
    "task_reminder_override",
    "notification_settings",
    "push_subscription",
    "notification_log",
];

async fn table_count(pool: &PgPool) -> i64 {
    sqlx::query(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'data' AND table_name = ANY($1)",
    )
    .bind(MVP_TABLES.map(String::from).to_vec())
    .fetch_one(pool)
    .await
    .unwrap()
    .get(0)
}

#[sqlx::test(migrations = false)]
async fn baseline_creates_all_tables_on_empty_db(test_pool: PgPool) {
    let pool = app_pool(&test_pool).await;
    recur_backend::db::migrate(&pool).await.unwrap();
    assert_eq!(table_count(&pool).await, MVP_TABLES.len() as i64);
}

#[sqlx::test(migrations = false)]
async fn baseline_keeps_legacy_schema_and_data(test_pool: PgPool) {
    let pool = app_pool(&test_pool).await;
    // Altes Spring/Hibernate-Schema samt Beispieldaten einspielen ...
    raw_sql(include_str!("fixtures/legacy_schema.sql"))
        .execute(&pool)
        .await
        .unwrap();

    // ... Migration darf nichts kaputt machen (zweimal: muss idempotent sein) ...
    recur_backend::db::migrate(&pool).await.unwrap();
    recur_backend::db::migrate(&pool).await.unwrap();

    // ... die Altdaten und Altspalten bleiben unberührt.
    let task = sqlx::query("SELECT name, project_id FROM task")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(task.get::<String, _>("name"), "Legacy-Task");
    assert_eq!(table_count(&pool).await, MVP_TABLES.len() as i64);
}

/// `0003` wandelt den alten Zähler `amount_did` in Completions um (dieselbe Regel
/// wie Spring) und lässt alles andere in Ruhe. Die Migration läuft schon beim
/// Aufbau der Test-DB, deshalb wird ihr SQL hier erneut ausgeführt: Sie ist
/// idempotent.
#[sqlx::test(migrations = false)]
async fn backfill_converts_legacy_counters_once(test_pool: PgPool) {
    let pool = app_pool(&test_pool).await;
    recur_backend::db::migrate(&pool).await.unwrap();
    sqlx::query("INSERT INTO app_user (id, email, first_name) VALUES ('11111111-1111-1111-1111-111111111111', 'a@example.com', 'A')")
        .execute(&pool)
        .await
        .unwrap();
    // (id-Endung, Frequenz, amount_did, last_amount_did_at, date_created, user)
    let tasks = [
        (
            "01",
            "DAILY",
            3,
            Some("2026-01-10 15:00:00+00"),
            "2026-01-01 08:00:00",
            true,
        ),
        ("02", "WEEKLY", 2, None, "2026-02-01 08:00:00", true),
        (
            "03",
            "ONCE",
            1,
            Some("2026-03-05 23:30:00+00"),
            "2026-03-01 08:00:00",
            true,
        ),
        ("04", "DAILY", 5, None, "2026-04-01 08:00:00", false), // ohne Besitzer: nicht anfassen
        ("05", "DAILY", 0, None, "2026-04-01 08:00:00", true),  // Zähler 0: nichts zu tun
    ];
    for (n, frequency, amount, last, created, owned) in tasks {
        sqlx::query(
            "INSERT INTO task (id, name, category, frequency, amount_did, last_amount_did_at, date_created, user_id)
             VALUES ($1::uuid, 'T', 'OTHER', $2, $3, $4::timestamptz, $5::timestamp,
                     CASE WHEN $6 THEN '11111111-1111-1111-1111-111111111111'::uuid END)",
        )
        .bind(format!("00000000-0000-0000-0000-0000000000{n}"))
        .bind(frequency)
        .bind(amount)
        .bind(last)
        .bind(created)
        .bind(owned)
        .execute(&pool)
        .await
        .unwrap();
    }
    // Task 05 hat schon einen echten Haken, Task 01 bekommt synthetische.
    sqlx::query(
        "INSERT INTO task_completion VALUES ('00000000-0000-0000-0000-000000000005', '2026-04-02')",
    )
    .execute(&pool)
    .await
    .unwrap();

    for _ in 0..2 {
        raw_sql(include_str!(
            "../migrations/0003_backfill_legacy_completions.sql"
        ))
        .execute(&pool)
        .await
        .unwrap();
    }

    let dates = |n: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT completion_date::text FROM task_completion WHERE task_id = $1::uuid ORDER BY 1",
            )
            .bind(format!("00000000-0000-0000-0000-0000000000{n}"))
            .fetch_all(&pool)
            .await
            .unwrap()
        }
    };
    assert_eq!(
        dates("01").await,
        ["2026-01-08", "2026-01-09", "2026-01-10"]
    );
    assert_eq!(
        dates("02").await,
        ["2026-01-25", "2026-02-01"],
        "ohne last_amount_did_at: date_created als Anker"
    );
    assert_eq!(dates("03").await, ["2026-03-05"]);
    assert!(dates("04").await.is_empty());
    assert_eq!(dates("05").await, ["2026-04-02"]);
}

/// Nach `0004` lässt sich ein User mit Zeilen in den Alt-Tabellen des Spring-Schemas
/// löschen: Mitgliedschaft und Tokens verschwinden, die Gruppe bleibt (`created_by`
/// wird `NULL`), der Task des Users bleibt ownerlos zurück (Rust löscht Tasks vorher
/// explizit, siehe `users::delete_me`).
#[sqlx::test(migrations = false)]
async fn user_deletion_cascades_through_legacy_tables(test_pool: PgPool) {
    let pool = app_pool(&test_pool).await;
    raw_sql(include_str!("fixtures/legacy_schema.sql"))
        .execute(&pool)
        .await
        .unwrap();
    // Zweimal migrieren: auch `0004` ist idempotent.
    recur_backend::db::migrate(&pool).await.unwrap();
    recur_backend::db::migrate(&pool).await.unwrap();

    let user = "11111111-1111-1111-1111-111111111111"; // aus der Fixture
    raw_sql(
        "INSERT INTO task_group (id, name, invite_code, created_by)
             VALUES ('aaaaaaaa-0000-0000-0000-000000000001', 'G', 'code1', '11111111-1111-1111-1111-111111111111');
         INSERT INTO task_group_member (group_id, user_id)
             VALUES ('aaaaaaaa-0000-0000-0000-000000000001', '11111111-1111-1111-1111-111111111111');
         INSERT INTO verification_token (id, expires_at, token, user_id)
             VALUES (gen_random_uuid(), now(), 't1', '11111111-1111-1111-1111-111111111111');",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("UPDATE task SET user_id = NULL")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM app_user WHERE id = $1::uuid")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    let count = |sql: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sql)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(count("SELECT count(*) FROM task_group_member").await, 0);
    assert_eq!(count("SELECT count(*) FROM verification_token").await, 0);
    assert_eq!(
        count("SELECT count(*) FROM task_group WHERE created_by IS NULL").await,
        1
    );
}

/// Auf Prod hängen Alt-Tabellen (`task_archived_by`, `task_assignee`, `task_hidden_for`)
/// per Fremdschlüssel am Task. Spring befüllt sie zum Beispiel beim Archivieren.
/// Nach `0005` lassen sich solche Tasks trotzdem löschen, einzeln und mit dem Konto.
#[sqlx::test(migrations = false)]
async fn tasks_with_legacy_child_rows_can_be_deleted(test_pool: PgPool) {
    let pool = app_pool(&test_pool).await;
    raw_sql(include_str!("fixtures/legacy_schema.sql"))
        .execute(&pool)
        .await
        .unwrap();
    recur_backend::db::migrate(&pool).await.unwrap();

    let clerk = MockClerk::start().await;
    clerk.add_user("user_ada", "ada@example.com", true, Some("Ada"));
    let token = clerk.token("user_ada");
    let state = clerk.app_state(pool.clone());

    // Zwei archivierte Tasks, beide mit Zeilen in allen drei Alt-Tabellen.
    let mut ids = Vec::new();
    for name in ["Eins", "Zwei"] {
        let (status, task) = send(
            &state,
            "POST",
            "/api/task",
            Some(&token),
            Some(json!({
                "name": name,
                "category": "OTHER",
                "frequency": "DAILY",
                "description": "Alt",
                "dateUntil": "2030-01-01T00:00:00Z",
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let id = task["id"].as_str().unwrap().to_string();
        send(
            &state,
            "PATCH",
            &format!("/api/task/{id}"),
            Some(&token),
            Some(json!({ "isArchived": true })),
        )
        .await;
        sqlx::query(
            "WITH ada AS (SELECT id FROM app_user WHERE email = 'ada@example.com'),
                  a AS (INSERT INTO task_archived_by SELECT $1::uuid, id FROM ada),
                  b AS (INSERT INTO task_assignee SELECT $1::uuid, id FROM ada)
             INSERT INTO task_hidden_for SELECT $1::uuid, id FROM ada",
        )
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
        ids.push(id);
    }

    let (status, body) = send(
        &state,
        "DELETE",
        &format!("/api/task/{}", ids[0]),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "Task mit Alt-Zeilen löschen: {body}"
    );

    let (status, _) = send(&state, "DELETE", "/api/auth/me", Some(&token), None).await;
    assert_eq!(
        status,
        StatusCode::NO_CONTENT,
        "Konto mit Alt-Zeilen löschen"
    );
    let rows: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM task WHERE name IN ('Eins', 'Zwei'))
              + (SELECT count(*) FROM task_archived_by)
              + (SELECT count(*) FROM task_assignee)
              + (SELECT count(*) FROM task_hidden_for)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rows, 0, "Tasks und Alt-Zeilen sind weg");
}
