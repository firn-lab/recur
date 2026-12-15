//! SQL der Task-Endpunkte (Spring: `TaskRepository` und Co.).
//!
//! Alle Funktionen nehmen die ID des angemeldeten Users und fassen nur dessen
//! Tasks an (`user_id = $…`). Sie akzeptieren einen Pool oder eine Transaktion.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use super::model::{
    Category, Frequency, NewTask, ReminderLeadTime, TaskChanges, TaskRow, enum_from_db, enum_to_db,
};
use crate::error::AppError;

/// Rohzeile mit Enums als Text, bevor sie in ein [`TaskRow`] übersetzt wird.
struct RawRow {
    id: Uuid,
    name: String,
    category: String,
    frequency: String,
    description: Option<String>,
    date_until: Option<NaiveDateTime>,
    date_created: Option<NaiveDateTime>,
    updated_at: Option<DateTime<Utc>>,
    is_favorite: Option<bool>,
    is_archived: Option<bool>,
    duration_minutes: Option<i32>,
    start_time: Option<NaiveDateTime>,
    completions: Vec<NaiveDate>,
    reminder_lead_time: Option<String>,
}

impl TryFrom<RawRow> for TaskRow {
    type Error = AppError;

    fn try_from(raw: RawRow) -> Result<Self, AppError> {
        Ok(Self {
            id: raw.id,
            name: raw.name,
            category: enum_from_db::<Category>(&raw.category)?,
            frequency: enum_from_db::<Frequency>(&raw.frequency)?,
            description: raw.description,
            date_until: raw.date_until,
            date_created: raw.date_created,
            updated_at: raw.updated_at,
            is_favorite: raw.is_favorite,
            is_archived: raw.is_archived,
            duration_minutes: raw.duration_minutes,
            start_time: raw.start_time,
            completions: raw.completions,
            reminder_lead_time: raw
                .reminder_lead_time
                .as_deref()
                .map(enum_from_db::<ReminderLeadTime>)
                .transpose()?,
        })
    }
}

/// Lädt Tasks des Users, neueste zuerst. `id` beschränkt auf einen Task,
/// `only_archived`/`only_favorites` filtern (die Prüfung, wer wann Vorrang hat,
/// liegt beim Aufrufer).
pub async fn fetch(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Option<Uuid>,
    only_archived: bool,
    only_favorites: bool,
) -> Result<Vec<TaskRow>, AppError> {
    let rows = sqlx::query_as!(
        RawRow,
        r#"SELECT t.id, t.name, t.category, t.frequency, t.description, t.date_until,
                  t.date_created, t.updated_at, t.is_favorite, t.is_archived,
                  t.duration_minutes, t.start_time,
                  ARRAY(SELECT c.completion_date FROM task_completion c
                        WHERE c.task_id = t.id AND c.completion_date IS NOT NULL
                        ORDER BY c.completion_date) AS "completions!: Vec<NaiveDate>",
                  o.reminder_lead_time AS "reminder_lead_time?"
           FROM task t
           LEFT JOIN task_reminder_override o ON o.task_id = t.id AND o.user_id = t.user_id
           WHERE t.user_id = $1
             AND ($2::uuid IS NULL OR t.id = $2)
             AND (NOT $3 OR t.is_archived IS TRUE)
             AND (NOT $4 OR t.is_favorite IS TRUE)
           ORDER BY t.date_created DESC, t.id"#,
        user_id,
        id,
        only_archived,
        only_favorites
    )
    .fetch_all(db)
    .await?;
    rows.into_iter().map(TaskRow::try_from).collect()
}

/// Legt einen Task an und gibt seine ID zurück.
pub async fn insert(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    task: &NewTask,
    now: DateTime<Utc>,
) -> Result<Uuid, AppError> {
    let id = Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO task (id, name, category, frequency, description, date_until, date_created,
                           start_time, duration_minutes, is_favorite, is_archived, user_id, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, false, false, $10, $11)",
        id,
        task.name,
        enum_to_db(&task.category),
        enum_to_db(&task.frequency),
        task.description,
        task.date_until,
        now.naive_utc(),
        task.start_time,
        task.duration_minutes,
        user_id,
        now
    )
    .execute(db)
    .await?;
    Ok(id)
}

/// Wendet die gesetzten Felder an (`None` = unverändert) und setzt `updated_at`.
/// Gibt zurück, ob der Task dem User gehört.
pub async fn update(
    db: impl PgExecutor<'_>,
    id: Uuid,
    user_id: Uuid,
    changes: &TaskChanges,
    is_favorite: Option<bool>,
    is_archived: Option<bool>,
    now: DateTime<Utc>,
) -> Result<bool, AppError> {
    let result = sqlx::query!(
        "UPDATE task SET name = COALESCE($3, name),
                         category = COALESCE($4, category),
                         frequency = COALESCE($5, frequency),
                         description = COALESCE($6, description),
                         date_until = COALESCE($7, date_until),
                         duration_minutes = COALESCE($8, duration_minutes),
                         start_time = COALESCE($9, start_time),
                         is_favorite = COALESCE($10, is_favorite),
                         is_archived = COALESCE($11, is_archived),
                         updated_at = $12
         WHERE id = $1 AND user_id = $2",
        id,
        user_id,
        changes.name,
        changes.category.as_ref().map(enum_to_db),
        changes.frequency.as_ref().map(enum_to_db),
        changes.description,
        changes.date_until,
        changes.duration_minutes,
        changes.start_time,
        is_favorite,
        is_archived,
        now
    )
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Felder, die vor einer Änderung der Completions gebraucht werden.
pub struct Locked {
    pub frequency: Frequency,
    pub date_created: Option<NaiveDateTime>,
    pub is_archived: bool,
}

/// Sperrt den Task des Users für die Dauer der Transaktion (`FOR UPDATE`), damit
/// zwei gleichzeitige Haken die Intervall-Regel nicht umgehen. `None`, wenn er
/// nicht existiert oder jemand anderem gehört.
pub async fn lock(
    db: impl PgExecutor<'_>,
    id: Uuid,
    user_id: Uuid,
) -> Result<Option<Locked>, AppError> {
    let row = sqlx::query!(
        "SELECT frequency, date_created, is_archived FROM task
         WHERE id = $1 AND user_id = $2 FOR UPDATE",
        id,
        user_id
    )
    .fetch_optional(db)
    .await?;
    row.map(|row| {
        Ok(Locked {
            frequency: enum_from_db(&row.frequency)?,
            date_created: row.date_created,
            is_archived: row.is_archived.unwrap_or(false),
        })
    })
    .transpose()
}

/// Alle Haken eines Tasks.
pub async fn completions(
    db: impl PgExecutor<'_>,
    task_id: Uuid,
) -> Result<Vec<NaiveDate>, AppError> {
    Ok(sqlx::query_scalar!(
        "SELECT completion_date FROM task_completion
         WHERE task_id = $1 AND completion_date IS NOT NULL",
        task_id
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .flatten()
    .collect())
}

/// Hakt einen Tag ab (erneutes Abhaken ist ein No-op).
pub async fn add_completion(
    db: impl PgExecutor<'_>,
    task_id: Uuid,
    date: NaiveDate,
) -> Result<(), AppError> {
    sqlx::query!(
        "INSERT INTO task_completion (task_id, completion_date) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
        task_id,
        date
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Entfernt den Haken eines Tages (kein Fehler, wenn er fehlt).
pub async fn remove_completion(
    db: impl PgExecutor<'_>,
    task_id: Uuid,
    date: NaiveDate,
) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM task_completion WHERE task_id = $1 AND completion_date = $2",
        task_id,
        date
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Entfernt alle Haken eines Tasks.
pub async fn clear_completions(db: impl PgExecutor<'_>, task_id: Uuid) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM task_completion WHERE task_id = $1", task_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Setzt `updated_at` (damit das Frontend-Polling die Änderung als neuer erkennt).
pub async fn touch(db: impl PgExecutor<'_>, id: Uuid, now: DateTime<Utc>) -> Result<(), AppError> {
    sqlx::query!("UPDATE task SET updated_at = $2 WHERE id = $1", id, now)
        .execute(db)
        .await?;
    Ok(())
}

/// Setzt oder löscht (`None`) den Erinnerungs-Vorlauf des Users für einen Task.
pub async fn set_reminder_lead_time(
    db: impl PgExecutor<'_>,
    task_id: Uuid,
    user_id: Uuid,
    lead_time: Option<ReminderLeadTime>,
) -> Result<(), AppError> {
    match lead_time {
        Some(lead_time) => {
            sqlx::query!(
                "INSERT INTO task_reminder_override (id, task_id, user_id, reminder_lead_time)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (task_id, user_id)
                 DO UPDATE SET reminder_lead_time = EXCLUDED.reminder_lead_time",
                Uuid::new_v4(),
                task_id,
                user_id,
                enum_to_db(&lead_time)
            )
            .execute(db)
            .await?;
        }
        None => {
            sqlx::query!(
                "DELETE FROM task_reminder_override WHERE task_id = $1 AND user_id = $2",
                task_id,
                user_id
            )
            .execute(db)
            .await?;
        }
    }
    Ok(())
}

/// Gehört der Task dem User und ist er archiviert? (`None`: gibt es nicht / nicht deiner.)
pub async fn is_archived(
    db: impl PgExecutor<'_>,
    id: Uuid,
    user_id: Uuid,
) -> Result<Option<bool>, AppError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT is_archived IS TRUE AS "archived!" FROM task WHERE id = $1 AND user_id = $2"#,
        id,
        user_id
    )
    .fetch_optional(db)
    .await?)
}

/// Löscht Tasks samt abhängiger Zeilen (`notification_log`, Override, Completions).
/// `only_id = None` löscht alle Tasks des Users. Gehört in eine Transaktion.
pub async fn delete(
    tx: &mut sqlx::PgConnection,
    user_id: Uuid,
    only_id: Option<Uuid>,
) -> Result<(), AppError> {
    // Die Kindtabellen haben Fremdschlüssel ohne Cascade, sie müssen zuerst weg.
    sqlx::query!(
        "DELETE FROM notification_log WHERE task_id IN
         (SELECT id FROM task WHERE user_id = $1 AND ($2::uuid IS NULL OR id = $2))",
        user_id,
        only_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM task_reminder_override WHERE task_id IN
         (SELECT id FROM task WHERE user_id = $1 AND ($2::uuid IS NULL OR id = $2))",
        user_id,
        only_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM task_completion WHERE task_id IN
         (SELECT id FROM task WHERE user_id = $1 AND ($2::uuid IS NULL OR id = $2))",
        user_id,
        only_id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM task WHERE user_id = $1 AND ($2::uuid IS NULL OR id = $2)",
        user_id,
        only_id
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}
