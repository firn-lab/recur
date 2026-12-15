//! Erinnerungen und «Überfällig»-Meldungen per Web-Push (Spring:
//! `TaskReminderScheduler` und `NotificationDispatchService`).
//!
//! Ein Hintergrund-Task prüft alle 15 Minuten, welche Tasks sich ihrer
//! Fälligkeit nähern oder sie überschritten haben. Pro Task, Empfänger und Typ
//! geht höchstens eine Nachricht raus (Dedup über `notification_log`).

use std::time::Duration;

use chrono::{DateTime, NaiveDateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::{
    AppState,
    error::AppError,
    push::SendOutcome,
    subscriptions,
    tasks::model::{ReminderLeadTime, enum_from_db},
};

/// Abstand zwischen zwei Läufen.
const INTERVAL: Duration = Duration::from_secs(15 * 60);
/// Wartezeit vor dem ersten Lauf nach dem Start.
const FIRST_RUN_DELAY: Duration = Duration::from_secs(60);
/// Schlüssel des Postgres-Advisory-Locks (beliebig, aber fest: «recur»).
const LOCK_KEY: i64 = 0x0052_4543_5552;
/// Ab wann ein zeitgebundener Task (mit Startzeit) als überfällig gilt.
const OVERDUE_AFTER_TIMED: chrono::Duration = chrono::Duration::hours(1);
/// Ab wann ein Task ohne Startzeit als überfällig gilt.
const OVERDUE_AFTER_ALL_DAY: chrono::Duration = chrono::Duration::days(1);

/// Welche Nachricht fällig ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// «Bald fällig».
    Reminder,
    /// «Überfällig».
    Overdue,
}

impl Kind {
    /// Wert in `notification_log.type`.
    fn db_value(self) -> &'static str {
        match self {
            Self::Reminder => "REMINDER",
            Self::Overdue => "OVERDUE",
        }
    }

    /// Titel und Text der Push-Nachricht (wie in Spring).
    fn message(self, task_name: &str) -> (&'static str, String) {
        match self {
            Self::Reminder => ("Bald fällig", format!("\"{task_name}\" ist bald fällig.")),
            Self::Overdue => ("Überfällig", format!("\"{task_name}\" ist überfällig.")),
        }
    }
}

/// Wie lange vor der Fälligkeit erinnert wird.
fn lead_duration(lead: ReminderLeadTime) -> chrono::Duration {
    match lead {
        ReminderLeadTime::AtDueTime => chrono::Duration::zero(),
        ReminderLeadTime::OneHour => chrono::Duration::hours(1),
        ReminderLeadTime::SixHours => chrono::Duration::hours(6),
        ReminderLeadTime::TwentyFourHours => chrono::Duration::hours(24),
        ReminderLeadTime::ThreeDays => chrono::Duration::days(3),
    }
}

/// Welche Nachrichten sind für einen Task jetzt fällig und noch nicht gesendet?
///
/// Reine Funktion, damit sich die Regeln ohne DB testen lassen. Beide Nachrichten
/// können im selben Lauf fällig sein (z. B. bei einem lange überfälligen Task).
pub fn due(
    now: NaiveDateTime,
    date_until: NaiveDateTime,
    has_start_time: bool,
    lead: ReminderLeadTime,
    already_sent: &[String],
) -> Vec<Kind> {
    let mut kinds = Vec::new();
    if !already_sent.iter().any(|t| t == Kind::Reminder.db_value())
        && now >= date_until - lead_duration(lead)
    {
        kinds.push(Kind::Reminder);
    }
    let overdue_after = if has_start_time {
        OVERDUE_AFTER_TIMED
    } else {
        OVERDUE_AFTER_ALL_DAY
    };
    if !already_sent.iter().any(|t| t == Kind::Overdue.db_value())
        && now >= date_until + overdue_after
    {
        kinds.push(Kind::Overdue);
    }
    kinds
}

/// Ein Task, für den noch eine Nachricht ausstehen könnte.
struct Candidate {
    task_id: Uuid,
    user_id: Uuid,
    name: String,
    date_until: NaiveDateTime,
    start_time: Option<NaiveDateTime>,
    override_lead: Option<String>,
    settings_lead: Option<String>,
    push_enabled: Option<bool>,
    sent: Vec<String>,
}

/// Was ein Lauf getan hat (für Log und Tests).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Der Lauf wurde übersprungen, weil eine andere Instanz ihn gerade macht.
    pub skipped: bool,
    /// Anzahl der als gesendet eingetragenen Nachrichten (`notification_log`).
    pub logged: usize,
    /// Anzahl der Push-Anfragen, die der Push-Dienst angenommen hat.
    pub delivered: usize,
}

/// Startet den Hintergrund-Task. Ohne konfigurierte VAPID-Keys tut er nichts
/// (sonst würden Erinnerungen als gesendet eingetragen, ohne rauszugehen).
pub fn spawn(state: AppState) {
    if state.push.is_none() {
        tracing::warn!("VAPID-Keys nicht gesetzt: Push und Erinnerungen sind deaktiviert");
        return;
    }
    tokio::spawn(async move {
        let start = tokio::time::Instant::now() + FIRST_RUN_DELAY;
        let mut ticker = tokio::time::interval_at(start, INTERVAL);
        // Dauert ein Lauf länger als das Intervall, entfallen die verpassten Läufe.
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            match run_once(&state, Utc::now()).await {
                Ok(summary) if summary.skipped => {
                    tracing::debug!("Erinnerungen: Lauf übersprungen (Lock belegt)")
                }
                Ok(summary) => tracing::info!(
                    "Erinnerungen: {} Nachrichten eingetragen, {} Push-Anfragen angenommen",
                    summary.logged,
                    summary.delivered
                ),
                Err(error) => tracing::error!("Erinnerungen: Lauf fehlgeschlagen: {error:?}"),
            }
        }
    });
}

/// Ein Lauf: fällige Nachrichten senden und eintragen.
///
/// `now` wird übergeben, damit Tests die Uhr steuern können. Ein
/// Advisory-Lock sorgt dafür, dass bei mehreren Instanzen nur eine arbeitet.
pub async fn run_once(state: &AppState, now: DateTime<Utc>) -> Result<Summary, AppError> {
    // Der Lock gehört zur Verbindung (Session): Er wird auf derselben Verbindung
    // wieder freigegeben, und fällt auch weg, wenn sie abbricht.
    let mut lock_conn = state.pool.acquire().await?;
    let locked = sqlx::query_scalar!(r#"SELECT pg_try_advisory_lock($1) AS "locked!""#, LOCK_KEY)
        .fetch_one(&mut *lock_conn)
        .await?;
    if !locked {
        return Ok(Summary {
            skipped: true,
            ..Summary::default()
        });
    }

    let result = process(state, now).await;

    sqlx::query!("SELECT pg_advisory_unlock($1)", LOCK_KEY)
        .fetch_one(&mut *lock_conn)
        .await?;
    result
}

/// Der eigentliche Lauf (unter dem Lock).
async fn process(state: &AppState, now: DateTime<Utc>) -> Result<Summary, AppError> {
    let mut summary = Summary::default();
    let naive_now = now.naive_utc();

    for candidate in candidates(state).await? {
        // Override des Tasks vor Kontoeinstellung vor Standard (24 h).
        let lead = [&candidate.override_lead, &candidate.settings_lead]
            .into_iter()
            .flatten()
            .find_map(|text| enum_from_db::<ReminderLeadTime>(text).ok())
            .unwrap_or(ReminderLeadTime::TwentyFourHours);

        let kinds = due(
            naive_now,
            candidate.date_until,
            candidate.start_time.is_some(),
            lead,
            &candidate.sent,
        );
        for kind in kinds {
            // Ohne eigene Einstellung gilt Push als an (wie die Standardwerte in Spring).
            if candidate.push_enabled.unwrap_or(true) {
                summary.delivered += notify(state, &candidate, kind).await?;
            }
            // Auch bei ausgeschaltetem Push eintragen, damit die Erinnerung nicht
            // später nachgeholt wird, wenn der User Push wieder einschaltet.
            record(state, &candidate, kind, now).await?;
            summary.logged += 1;
        }
    }
    Ok(summary)
}

/// Lädt alle Tasks, bei denen noch eine Nachricht fehlt.
async fn candidates(state: &AppState) -> Result<Vec<Candidate>, AppError> {
    let rows = sqlx::query!(
        r#"SELECT t.id AS task_id, t.user_id AS "user_id!", t.name,
                  t.date_until AS "date_until!", t.start_time,
                  o.reminder_lead_time AS "override_lead?",
                  s.reminder_lead_time AS "settings_lead?",
                  s.push_enabled AS "push_enabled?",
                  ARRAY(SELECT l.type FROM notification_log l
                        WHERE l.task_id = t.id AND l.recipient_id = t.user_id) AS "sent!: Vec<String>"
           FROM task t
           JOIN app_user u ON u.id = t.user_id
           LEFT JOIN task_reminder_override o ON o.task_id = t.id AND o.user_id = t.user_id
           LEFT JOIN notification_settings s ON s.user_id = t.user_id
           WHERE t.is_archived IS NOT TRUE
             AND t.date_until IS NOT NULL
             AND u.enabled IS NOT FALSE
             AND (SELECT count(*) FROM notification_log l
                  WHERE l.task_id = t.id AND l.recipient_id = t.user_id) < 2"#
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Candidate {
            task_id: row.task_id,
            user_id: row.user_id,
            name: row.name,
            date_until: row.date_until,
            start_time: row.start_time,
            override_lead: row.override_lead,
            settings_lead: row.settings_lead,
            push_enabled: row.push_enabled,
            sent: row.sent,
        })
        .collect())
}

/// Sendet die Nachricht an alle Geräte des Users. Gibt die Zahl der angenommenen Anfragen zurück.
async fn notify(state: &AppState, candidate: &Candidate, kind: Kind) -> Result<usize, AppError> {
    let Some(push) = &state.push else {
        return Ok(0);
    };
    let (title, body) = kind.message(&candidate.name);
    let payload = json!({ "title": title, "body": body }).to_string();

    let mut delivered = 0;
    for subscription in subscriptions::of_user(&state.pool, candidate.user_id).await? {
        match push.send(&subscription, &payload).await {
            SendOutcome::Delivered => delivered += 1,
            // Der Browser hat die Subscription widerrufen: Weiter zu versuchen bringt nichts.
            SendOutcome::Gone => subscriptions::remove(&state.pool, &subscription.endpoint).await?,
            SendOutcome::Failed => {}
        }
    }
    Ok(delivered)
}

/// Trägt die Nachricht als gesendet ein (`UNIQUE (task_id, recipient_id, type)`).
async fn record(
    state: &AppState,
    candidate: &Candidate,
    kind: Kind,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    sqlx::query!(
        "INSERT INTO notification_log (id, task_id, recipient_id, type, sent_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (task_id, recipient_id, type) DO NOTHING",
        Uuid::new_v4(),
        candidate.task_id,
        candidate.user_id,
        kind.db_value(),
        now
    )
    .execute(&state.pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        s.parse().unwrap()
    }

    fn kinds(now: &str, lead: ReminderLeadTime, timed: bool, sent: &[&str]) -> Vec<Kind> {
        let sent: Vec<String> = sent.iter().map(|s| s.to_string()).collect();
        due(at(now), at("2026-06-10T12:00:00"), timed, lead, &sent)
    }

    #[test]
    fn reminder_starts_at_due_minus_lead_time() {
        let lead = ReminderLeadTime::SixHours;
        assert!(kinds("2026-06-10T05:59:59", lead, true, &[]).is_empty());
        assert_eq!(
            kinds("2026-06-10T06:00:00", lead, true, &[]),
            [Kind::Reminder]
        );
        assert_eq!(
            kinds(
                "2026-06-10T12:00:00",
                ReminderLeadTime::AtDueTime,
                true,
                &[]
            ),
            [Kind::Reminder]
        );
        assert!(
            kinds(
                "2026-06-07T11:59:59",
                ReminderLeadTime::ThreeDays,
                true,
                &[]
            )
            .is_empty()
        );
        assert_eq!(
            kinds(
                "2026-06-07T12:00:00",
                ReminderLeadTime::ThreeDays,
                true,
                &[]
            ),
            [Kind::Reminder]
        );
    }

    #[test]
    fn overdue_after_one_hour_with_start_time_and_one_day_without() {
        let lead = ReminderLeadTime::OneHour;
        assert_eq!(
            kinds("2026-06-10T12:59:59", lead, true, &["REMINDER"]),
            [] as [Kind; 0]
        );
        assert_eq!(
            kinds("2026-06-10T13:00:00", lead, true, &["REMINDER"]),
            [Kind::Overdue]
        );
        assert!(kinds("2026-06-11T11:59:59", lead, false, &["REMINDER"]).is_empty());
        assert_eq!(
            kinds("2026-06-11T12:00:00", lead, false, &["REMINDER"]),
            [Kind::Overdue]
        );
    }

    #[test]
    fn each_kind_is_sent_at_most_once() {
        let lead = ReminderLeadTime::OneHour;
        assert!(kinds("2026-06-20T00:00:00", lead, true, &["REMINDER", "OVERDUE"]).is_empty());
        // Bei einem lange überfälligen Task sind beide fällig, solange nichts gesendet wurde.
        assert_eq!(
            kinds("2026-06-20T00:00:00", lead, true, &[]),
            [Kind::Reminder, Kind::Overdue]
        );
        assert_eq!(
            kinds("2026-06-20T00:00:00", lead, true, &["OVERDUE"]),
            [Kind::Reminder]
        );
    }

    #[test]
    fn messages_match_spring() {
        assert_eq!(
            Kind::Reminder.message("Lesen"),
            ("Bald fällig", "\"Lesen\" ist bald fällig.".to_string())
        );
        assert_eq!(
            Kind::Overdue.message("Lesen"),
            ("Überfällig", "\"Lesen\" ist überfällig.".to_string())
        );
    }
}
