//! Typen der Task-Endpunkte: Enums, Requests (samt Validierung) und die Antwort.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::progress;
use crate::error::AppError;

/// Wie oft ein Task wiederholt wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Frequency {
    /// Einmalig.
    Once,
    /// Täglich.
    Daily,
    /// Wöchentlich.
    Weekly,
    /// Monatlich (30 Tage).
    Monthly,
    /// Jährlich (365 Tage).
    Yearly,
}

/// Kategorie eines Tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Category {
    /// Arbeit.
    Work,
    /// Schule.
    School,
    /// Persönlich.
    Personal,
    /// Sonstiges.
    Other,
}

/// Wie lange vor der Fälligkeit erinnert wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReminderLeadTime {
    /// Zur Fälligkeit.
    AtDueTime,
    /// 1 Stunde vorher.
    OneHour,
    /// 6 Stunden vorher.
    SixHours,
    /// 24 Stunden vorher.
    TwentyFourHours,
    /// 3 Tage vorher.
    ThreeDays,
}

/// Enum-Wert für die `varchar`-Spalte: derselbe Text wie im JSON (`"DAILY"`).
pub fn enum_to_db<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(text)) => text,
        _ => String::new(),
    }
}

/// Gegenstück zu [`enum_to_db`]. Ein unbekannter Wert in der DB ist ein interner Fehler.
pub fn enum_from_db<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, AppError> {
    serde_json::from_value(Value::String(text.to_string())).map_err(|error| {
        tracing::error!("Unbekannter Enum-Wert in der DB '{text}': {error}");
        AppError::Internal
    })
}

/// Eine Zeile aus `task` samt Completions und dem Erinnerungs-Override des Users.
pub struct TaskRow {
    /// ID.
    pub id: Uuid,
    /// Name.
    pub name: String,
    /// Kategorie.
    pub category: Category,
    /// Wiederholung.
    pub frequency: Frequency,
    /// Beschreibung.
    pub description: Option<String>,
    /// Fälligkeit/Ende (UTC).
    pub date_until: Option<NaiveDateTime>,
    /// Erstellzeitpunkt (UTC).
    pub date_created: Option<NaiveDateTime>,
    /// Letzte Änderung.
    pub updated_at: Option<DateTime<Utc>>,
    /// Favorit.
    pub is_favorite: Option<bool>,
    /// Archiviert.
    pub is_archived: Option<bool>,
    /// Dauer in Minuten.
    pub duration_minutes: Option<i32>,
    /// Startzeit (UTC).
    pub start_time: Option<NaiveDateTime>,
    /// Abgehakte Tage.
    pub completions: Vec<NaiveDate>,
    /// Erinnerungs-Vorlauf des Users für diesen Task.
    pub reminder_lead_time: Option<ReminderLeadTime>,
}

/// Ein Task, wie er an den Client geht. Die Gruppenfelder (`project`,
/// `completedBy`, `assignedMembers`, `archivedBy`) sind immer leer, damit die
/// JSON-Form der von Spring entspricht (Gruppen sind Phase 2).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskResponse {
    id: Uuid,
    name: String,
    category: Category,
    frequency: Frequency,
    description: Option<String>,
    date_until: Option<DateTime<Utc>>,
    progress: f64,
    date_created: Option<DateTime<Utc>>,
    updated_at: Option<DateTime<Utc>>,
    days_in_span: Option<i32>,
    amount_did: i32,
    last_amount_did_at: Option<DateTime<Utc>>,
    completions: Vec<NaiveDate>,
    is_favorite: bool,
    is_archived: bool,
    duration_minutes: Option<i32>,
    start_time: Option<DateTime<Utc>>,
    reminder_lead_time: Option<ReminderLeadTime>,
    project: Option<Value>,
    completed_by: Option<Value>,
    assigned_members: Vec<Value>,
    archived_by: Vec<Value>,
}

impl From<TaskRow> for TaskResponse {
    /// Berechnet Fortschritt und Co. aus den Completions (siehe [`progress`]).
    ///
    /// Die `timestamp`-Spalten ohne Zeitzone gelten als UTC (`and_utc`).
    fn from(row: TaskRow) -> Self {
        let derived = progress::compute(
            row.frequency,
            row.date_created,
            row.date_until,
            &row.completions,
        );
        Self {
            id: row.id,
            name: row.name,
            category: row.category,
            frequency: row.frequency,
            description: row.description,
            date_until: row.date_until.map(|d| d.and_utc()),
            progress: derived.progress,
            date_created: row.date_created.map(|d| d.and_utc()),
            updated_at: row.updated_at,
            days_in_span: derived.days_in_span,
            amount_did: derived.amount_did,
            last_amount_did_at: derived.last_amount_did_at,
            completions: row.completions,
            is_favorite: row.is_favorite.unwrap_or(false),
            is_archived: row.is_archived.unwrap_or(false),
            duration_minutes: row.duration_minutes,
            start_time: row.start_time.map(|d| d.and_utc()),
            reminder_lead_time: row.reminder_lead_time,
            project: None,
            completed_by: None,
            assigned_members: Vec::new(),
            archived_by: Vec::new(),
        }
    }
}

/// Body von `POST /api/task`. Alle Felder sind `Option`, damit fehlende Felder
/// eine Validierungsmeldung statt eines JSON-Fehlers ergeben.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTask {
    name: Option<String>,
    category: Option<Category>,
    frequency: Option<Frequency>,
    description: Option<String>,
    date_until: Option<DateTime<Utc>>,
    duration_minutes: Option<i32>,
    start_time: Option<DateTime<Utc>>,
}

/// Geprüfte Werte für das Anlegen eines Tasks.
pub struct NewTask {
    /// Name.
    pub name: String,
    /// Kategorie.
    pub category: Category,
    /// Wiederholung.
    pub frequency: Frequency,
    /// Beschreibung.
    pub description: String,
    /// Fälligkeit/Ende (UTC).
    pub date_until: NaiveDateTime,
    /// Dauer in Minuten.
    pub duration_minutes: Option<i32>,
    /// Startzeit (UTC).
    pub start_time: Option<NaiveDateTime>,
}

impl CreateTask {
    /// Prüft alle Pflichtfelder (POST ist strikt, siehe `Task.OnCreate` in Spring).
    pub fn validate(self) -> Result<NewTask, AppError> {
        let mut errors = Errors::default();
        if self.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
            errors.add("name", "Name ist erforderlich");
        } else {
            check_name(&mut errors, self.name.as_deref());
        }
        if self.category.is_none() {
            errors.add("category", "Kategorie ist erforderlich");
        }
        if self.frequency.is_none() {
            errors.add("frequency", "Frequenz ist erforderlich");
        }
        if self
            .description
            .as_deref()
            .is_none_or(|d| d.trim().is_empty())
        {
            errors.add("description", "Beschreibung ist erforderlich");
        } else {
            check_description(&mut errors, self.description.as_deref());
        }
        if self.date_until.is_none() {
            errors.add("dateUntil", "Fälligkeitsdatum ist erforderlich");
        }
        errors.finish()?;

        // Nach `finish` sind die Pflichtfelder sicher gesetzt.
        match (
            self.name,
            self.category,
            self.frequency,
            self.description,
            self.date_until,
        ) {
            (Some(name), Some(category), Some(frequency), Some(description), Some(date_until)) => {
                Ok(NewTask {
                    name,
                    category,
                    frequency,
                    description,
                    date_until: date_until.naive_utc(),
                    duration_minutes: self.duration_minutes,
                    start_time: self.start_time.map(|t| t.naive_utc()),
                })
            }
            _ => Err(AppError::Internal),
        }
    }
}

/// Body von `PATCH /api/task/{id}`: jedes Feld optional, `null` heisst «nicht ändern».
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchTask {
    name: Option<String>,
    category: Option<Category>,
    frequency: Option<Frequency>,
    description: Option<String>,
    date_until: Option<DateTime<Utc>>,
    duration_minutes: Option<i32>,
    start_time: Option<DateTime<Utc>>,
    is_favorite: Option<bool>,
    is_archived: Option<bool>,
}

/// Geprüfte, noch nicht angewendete Änderungen (`None` = unverändert).
pub struct TaskChanges {
    /// Name.
    pub name: Option<String>,
    /// Kategorie.
    pub category: Option<Category>,
    /// Wiederholung.
    pub frequency: Option<Frequency>,
    /// Beschreibung.
    pub description: Option<String>,
    /// Fälligkeit/Ende (UTC).
    pub date_until: Option<NaiveDateTime>,
    /// Dauer in Minuten.
    pub duration_minutes: Option<i32>,
    /// Startzeit (UTC).
    pub start_time: Option<NaiveDateTime>,
    /// Favorit.
    pub is_favorite: Option<bool>,
    /// Archiviert.
    pub is_archived: Option<bool>,
}

impl PatchTask {
    /// Prüft nur die gesetzten Felder.
    pub fn validate(self) -> Result<TaskChanges, AppError> {
        let mut errors = Errors::default();
        check_name(&mut errors, self.name.as_deref());
        check_description(&mut errors, self.description.as_deref());
        errors.finish()?;
        Ok(TaskChanges {
            name: self.name,
            category: self.category,
            frequency: self.frequency,
            description: self.description,
            date_until: self.date_until.map(|d| d.naive_utc()),
            duration_minutes: self.duration_minutes,
            start_time: self.start_time.map(|d| d.naive_utc()),
            is_favorite: self.is_favorite,
            is_archived: self.is_archived,
        })
    }
}

/// Query-Parameter von `GET /api/task`.
#[derive(Debug, Default, Deserialize)]
pub struct ListParams {
    /// `true`: nur archivierte Tasks. Hat Vorrang vor `favorite`.
    pub archived: Option<bool>,
    /// `true`: nur Favoriten.
    pub favorite: Option<bool>,
}

/// Query-Parameter von `PATCH /api/task/{id}`. Die Gruppen-Parameter von Spring
/// (`amountDid`, `unassignProject`, `hidden`) werden bewusst nicht gelesen.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchParams {
    /// `true`: alle Haken löschen.
    pub reset_progress: Option<bool>,
    /// Setzt den Favoriten-Status.
    pub favorite: Option<bool>,
    /// Setzt den Archiv-Status.
    pub archived: Option<bool>,
}

/// Body von `PUT /api/task/{id}/reminder-lead-time`. `null` oder fehlend löscht den Override.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderLeadTimeBody {
    /// Erinnerungs-Vorlauf des Users für diesen Task.
    pub reminder_lead_time: Option<ReminderLeadTime>,
}

/// Sammelt Validierungsfehler pro Feld und formatiert sie wie Spring
/// (`{feld=Meldung, ...}`).
#[derive(Default)]
struct Errors(BTreeMap<&'static str, &'static str>);

impl Errors {
    fn add(&mut self, field: &'static str, message: &'static str) {
        self.0.insert(field, message);
    }

    fn finish(self) -> Result<(), AppError> {
        if self.0.is_empty() {
            return Ok(());
        }
        let parts: Vec<String> = self.0.iter().map(|(f, m)| format!("{f}={m}")).collect();
        Err(AppError::BadRequest(format!("{{{}}}", parts.join(", "))))
    }
}

fn check_name(errors: &mut Errors, name: Option<&str>) {
    if name.is_some_and(|n| !(2..=40).contains(&n.chars().count())) {
        errors.add("name", "Name muss zwischen 2 und 40 Zeichen lang sein");
    }
}

fn check_description(errors: &mut Errors, description: Option<&str>) {
    if description.is_some_and(|d| d.chars().count() > 200) {
        errors.add(
            "description",
            "Beschreibung darf maximal 200 Zeichen lang sein",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(json: &str) -> Result<NewTask, AppError> {
        serde_json::from_str::<CreateTask>(json).unwrap().validate()
    }

    fn message(result: Result<NewTask, AppError>) -> String {
        match result {
            Err(AppError::BadRequest(message)) => message,
            _ => panic!("erwartet: BadRequest"),
        }
    }

    #[test]
    fn create_requires_all_mandatory_fields() {
        let text = message(create("{}"));
        assert_eq!(
            text,
            concat!(
                "{category=Kategorie ist erforderlich, dateUntil=Fälligkeitsdatum ist erforderlich, ",
                "description=Beschreibung ist erforderlich, frequency=Frequenz ist erforderlich, ",
                "name=Name ist erforderlich}"
            )
        );
    }

    #[test]
    fn create_checks_lengths() {
        let long = "x".repeat(201);
        let text = message(create(&format!(
            r#"{{"name":"a","category":"WORK","frequency":"DAILY","description":"{long}","dateUntil":"2026-02-01T00:00:00Z"}}"#
        )));
        assert_eq!(
            text,
            "{description=Beschreibung darf maximal 200 Zeichen lang sein, name=Name muss zwischen 2 und 40 Zeichen lang sein}"
        );
    }

    #[test]
    fn create_accepts_valid_input() {
        let task = create(
            r#"{"name":"Lesen","category":"PERSONAL","frequency":"WEEKLY","description":"Jeden Tag","dateUntil":"2026-02-01T10:00:00Z"}"#,
        )
        .unwrap();
        assert_eq!(task.frequency, Frequency::Weekly);
        assert_eq!(task.duration_minutes, None);
    }

    #[test]
    fn patch_validates_only_given_fields() {
        assert!(PatchTask::default().validate().is_ok());
        let bad = PatchTask {
            name: Some("x".into()),
            ..Default::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn unknown_enum_value_is_a_json_error() {
        assert!(serde_json::from_str::<CreateTask>(r#"{"frequency":"HOURLY"}"#).is_err());
    }
}
