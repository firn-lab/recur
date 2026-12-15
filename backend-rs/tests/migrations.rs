//! Tests für `migrations/0001_baseline.sql`: Sie muss sowohl auf einer leeren DB
//! als auch auf dem bestehenden Hibernate-Schema laufen.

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

/// Pool mit demselben `search_path=data` wie im echten Betrieb, auf der Test-DB.
async fn app_pool(test_pool: &PgPool) -> PgPool {
    recur_backend::db::connect_with(test_pool.connect_options().as_ref().clone())
        .await
        .unwrap()
}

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
