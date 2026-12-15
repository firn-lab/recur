//! Task-Endpunkte unter `/api/task` (Spring: `TaskController` + `TaskService`).
//!
//! Alle Handler nehmen `AuthUser` als Parameter und sehen deshalb nur die Tasks
//! des angemeldeten Users. Ein fremder Task verhält sich wie ein nicht
//! vorhandener (404). Gruppen/Projekte (Phase 2) werden nicht unterstützt.

pub mod model;
pub mod progress;
pub(crate) mod queries;

use axum::{Json, extract::State, http::StatusCode};
use chrono::{NaiveDate, Utc};
use uuid::Uuid;

use self::model::{
    CreateTask, ListParams, PatchParams, PatchTask, ReminderLeadTimeBody, TaskResponse,
};
use crate::{
    AppState,
    auth::AuthUser,
    error::AppError,
    extract::{AppJson, AppPath, AppQuery},
};

/// Fehler für einen Task, den es nicht gibt (oder der jemand anderem gehört).
fn not_found(id: Uuid) -> AppError {
    AppError::NotFound(format!("Task mit ID {id} wurde nicht gefunden"))
}

/// Meldung bei Änderungen am Verlauf eines archivierten Tasks (#155: read-only).
const ARCHIVED_MSG: &str = "Archivierte Aufgaben können nicht mehr bearbeitet werden";

/// Lädt einen Task des Users als Antwort.
async fn load(state: &AppState, user_id: Uuid, id: Uuid) -> Result<Json<TaskResponse>, AppError> {
    queries::fetch(&state.pool, user_id, Some(id), false, false)
        .await?
        .into_iter()
        .next()
        .map(|row| Json(row.into()))
        .ok_or_else(|| not_found(id))
}

/// `GET /api/task`: alle eigenen Tasks. `?archived=true` oder `?favorite=true`
/// filtern, `archived` hat Vorrang.
pub async fn list(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppQuery(params): AppQuery<ListParams>,
) -> Result<Json<Vec<TaskResponse>>, AppError> {
    let only_archived = params.archived == Some(true);
    let only_favorites = params.favorite == Some(true) && !only_archived;
    let rows = queries::fetch(&state.pool, user.id, None, only_archived, only_favorites).await?;
    Ok(Json(rows.into_iter().map(TaskResponse::from).collect()))
}

/// `GET /api/task/{id}`
pub async fn get_one(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(id): AppPath<Uuid>,
) -> Result<Json<TaskResponse>, AppError> {
    load(&state, user.id, id).await
}

/// `POST /api/task`: legt einen Task an (strikte Validierung), Antwort 201.
pub async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppJson(body): AppJson<CreateTask>,
) -> Result<(StatusCode, Json<TaskResponse>), AppError> {
    let task = body.validate()?;
    let id = queries::insert(&state.pool, user.id, &task, Utc::now()).await?;
    Ok((StatusCode::CREATED, load(&state, user.id, id).await?))
}

/// `PATCH /api/task/{id}`: partielles Update. Feld `null` oder fehlend heisst
/// «nicht ändern». Query-Parameter `favorite`/`archived` setzen die Flags,
/// `resetProgress=true` löscht alle Haken.
pub async fn patch(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(id): AppPath<Uuid>,
    AppQuery(params): AppQuery<PatchParams>,
    AppJson(body): AppJson<PatchTask>,
) -> Result<Json<TaskResponse>, AppError> {
    let changes = body.validate()?;

    let mut tx = state.pool.begin().await?;
    let locked = queries::lock(&mut *tx, id, user.id)
        .await?
        .ok_or_else(|| not_found(id))?;

    // Wie in Spring gewinnt der Query-Parameter vor dem Body-Feld.
    let is_favorite = params.favorite.or(changes.is_favorite);
    let is_archived = params.archived.or(changes.is_archived);
    let reset = params.reset_progress == Some(true);
    if reset && is_archived.unwrap_or(locked.is_archived) {
        return Err(AppError::BadRequest(ARCHIVED_MSG.into()));
    }

    queries::update(
        &mut *tx,
        id,
        user.id,
        &changes,
        is_favorite,
        is_archived,
        Utc::now(),
    )
    .await?;
    if reset {
        queries::clear_completions(&mut *tx, id).await?;
    }
    tx.commit().await?;

    load(&state, user.id, id).await
}

/// `PUT /api/task/{id}/completions/{date}`: hakt einen Tag ab (`YYYY-MM-DD`).
pub async fn add_completion(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath((id, date)): AppPath<(Uuid, NaiveDate)>,
) -> Result<Json<TaskResponse>, AppError> {
    let mut tx = state.pool.begin().await?;
    let locked = queries::lock(&mut *tx, id, user.id)
        .await?
        .ok_or_else(|| not_found(id))?;
    if locked.is_archived {
        return Err(AppError::BadRequest(ARCHIVED_MSG.into()));
    }

    let existing = queries::completions(&mut *tx, id).await?;
    let today = Utc::now().date_naive();
    progress::check_completion(
        locked.frequency,
        locked.date_created,
        &existing,
        date,
        today,
    )
    .map_err(|message| AppError::BadRequest(message.into()))?;

    queries::add_completion(&mut *tx, id, date).await?;
    queries::touch(&mut *tx, id, Utc::now()).await?;
    tx.commit().await?;

    load(&state, user.id, id).await
}

/// `DELETE /api/task/{id}/completions/{date}`: macht einen Haken rückgängig.
pub async fn remove_completion(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath((id, date)): AppPath<(Uuid, NaiveDate)>,
) -> Result<Json<TaskResponse>, AppError> {
    let mut tx = state.pool.begin().await?;
    let locked = queries::lock(&mut *tx, id, user.id)
        .await?
        .ok_or_else(|| not_found(id))?;
    if locked.is_archived {
        return Err(AppError::BadRequest(ARCHIVED_MSG.into()));
    }

    queries::remove_completion(&mut *tx, id, date).await?;
    queries::touch(&mut *tx, id, Utc::now()).await?;
    tx.commit().await?;

    load(&state, user.id, id).await
}

/// `PUT /api/task/{id}/reminder-lead-time`: Erinnerungs-Vorlauf des Users für
/// diesen Task. `null` entfernt den Override (dann gilt die Kontoeinstellung).
pub async fn set_reminder_lead_time(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<ReminderLeadTimeBody>,
) -> Result<Json<TaskResponse>, AppError> {
    queries::is_archived(&state.pool, id, user.id)
        .await?
        .ok_or_else(|| not_found(id))?;
    queries::set_reminder_lead_time(&state.pool, id, user.id, body.reminder_lead_time).await?;
    load(&state, user.id, id).await
}

/// `DELETE /api/task/{id}`: löscht einen archivierten Task endgültig.
/// Nicht archivierte Tasks lassen sich nicht löschen (403).
pub async fn delete_one(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(id): AppPath<Uuid>,
) -> Result<StatusCode, AppError> {
    let archived = queries::is_archived(&state.pool, id, user.id)
        .await?
        .ok_or_else(|| not_found(id))?;
    if !archived {
        return Err(AppError::Forbidden(
            "Nur archivierte Aufgaben können gelöscht werden",
        ));
    }

    let mut tx = state.pool.begin().await?;
    queries::delete(&mut tx, user.id, Some(id)).await?;
    tx.commit().await?;
    Ok(StatusCode::OK)
}

/// `DELETE /api/task`: löscht alle eigenen Tasks.
pub async fn delete_all(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<StatusCode, AppError> {
    let mut tx = state.pool.begin().await?;
    queries::delete(&mut tx, user.id, None).await?;
    tx.commit().await?;
    Ok(StatusCode::OK)
}
