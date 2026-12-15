//! Fortschrittsberechnung und Abhak-Regeln. Reine Funktionen ohne DB, daher
//! direkt mit Unit-Tests abgedeckt (Spring: `TaskUtil`).
//!
//! Der Fortschritt wird nie gespeichert, sondern bei jeder Antwort aus den
//! Completions (`task_completion`) berechnet (#161).

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};

use super::model::Frequency;

/// Aus den Completions abgeleitete Werte eines Tasks.
#[derive(Debug, PartialEq)]
pub struct Progress {
    /// Tage zwischen Erstellung und Fälligkeit (`None`, wenn eines von beiden fehlt).
    pub days_in_span: Option<i32>,
    /// Anzahl der abgehakten Tage.
    pub amount_did: i32,
    /// Letzter abgehakter Tag, als Beginn dieses Tages in UTC.
    pub last_amount_did_at: Option<DateTime<Utc>>,
    /// Fortschritt in Prozent. Nicht auf 100 begrenzt, das macht das Frontend.
    pub progress: f64,
}

impl Frequency {
    /// Länge eines Wiederholungs-Intervalls in Tagen (`None` bei `ONCE`).
    pub fn interval_days(self) -> Option<i64> {
        match self {
            Self::Once => None,
            Self::Daily => Some(1),
            Self::Weekly => Some(7),
            Self::Monthly => Some(30),
            Self::Yearly => Some(365),
        }
    }
}

/// Berechnet die abgeleiteten Werte.
///
/// Der Fortschritt zählt über die ganze Spanne, nicht über die verstrichene
/// Zeit: `amount_did / (days_in_span / intervall) * 100`, jeder Haken bringt also
/// einen festen Betrag. `ONCE` ist nur 0 % oder 100 %.
pub fn compute(
    frequency: Frequency,
    date_created: Option<NaiveDateTime>,
    date_until: Option<NaiveDateTime>,
    completions: &[NaiveDate],
) -> Progress {
    let days_in_span = match (date_created, date_until) {
        // `num_days` schneidet wie Javas `Duration#toDays` Richtung 0 ab.
        (Some(created), Some(until)) => Some((until - created).num_days() as i32),
        _ => None,
    };
    let amount_did = completions.len() as i32;
    let last_amount_did_at = completions
        .iter()
        .max()
        .map(|date| date.and_time(chrono::NaiveTime::MIN).and_utc());

    let progress = match (frequency.interval_days(), days_in_span) {
        (None, _) => {
            if amount_did > 0 {
                100.0
            } else {
                0.0
            }
        }
        (Some(interval), Some(days)) if days > 0 => {
            let expected_repetitions = days as f64 / interval as f64;
            amount_did as f64 / expected_repetitions * 100.0
        }
        _ => 0.0,
    };

    Progress {
        days_in_span,
        amount_did,
        last_amount_did_at,
        progress,
    }
}

/// In welchem Frequenz-Intervall (gezählt ab Erstellung) liegt ein Datum?
/// `None` bei `ONCE` oder fehlendem Erstellungsdatum.
pub fn interval_index(
    frequency: Frequency,
    date_created: Option<NaiveDateTime>,
    date: NaiveDate,
) -> Option<i64> {
    let interval = frequency.interval_days()?;
    let created = date_created?.date();
    // `div_euclid` rundet wie `Math.floorDiv` nach unten (auch bei negativen Tagen).
    Some((date - created).num_days().div_euclid(interval))
}

/// Prüft, ob `date` abgehakt werden darf. Fehlermeldung wie in Spring.
///
/// - nicht in der Zukunft (UTC) und nicht vor der Erstellung
/// - `ONCE`: insgesamt nur ein Haken
/// - sonst höchstens ein Haken pro Frequenz-Intervall
pub fn check_completion(
    frequency: Frequency,
    date_created: Option<NaiveDateTime>,
    existing: &[NaiveDate],
    date: NaiveDate,
    today: NaiveDate,
) -> Result<(), &'static str> {
    if date > today {
        return Err("Ein Tag in der Zukunft kann nicht abgehakt werden");
    }
    if date_created.is_some_and(|created| date < created.date()) {
        return Err("Das Datum liegt vor der Erstellung dieser Aufgabe");
    }
    // Schon abgehakt: erneutes Abhaken ändert nichts (idempotent).
    if existing.contains(&date) {
        return Ok(());
    }
    if frequency == Frequency::Once {
        return if existing.is_empty() {
            Ok(())
        } else {
            Err("Dieser Task wurde bereits als erledigt markiert")
        };
    }
    if let Some(index) = interval_index(frequency, date_created, date) {
        let covered = existing
            .iter()
            .any(|other| interval_index(frequency, date_created, *other) == Some(index));
        if covered {
            return Err("Für dieses Frequenz-Intervall wurde bereits ein Tag abgehakt");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn at(s: &str) -> Option<NaiveDateTime> {
        Some(day(s).and_hms_opt(12, 0, 0).unwrap())
    }

    #[test]
    fn daily_over_ten_days_gives_ten_percent_per_check() {
        let done = [day("2026-01-01"), day("2026-01-02")];
        let p = compute(Frequency::Daily, at("2026-01-01"), at("2026-01-11"), &done);
        assert_eq!(p.days_in_span, Some(10));
        assert_eq!(p.amount_did, 2);
        assert_eq!(p.progress, 20.0);
        assert_eq!(
            p.last_amount_did_at,
            Some(day("2026-01-02").and_hms_opt(0, 0, 0).unwrap().and_utc())
        );
    }

    #[test]
    fn weekly_counts_expected_repetitions() {
        // 28 Tage / 7 = 4 erwartete Wiederholungen, 1 Haken = 25 %.
        let p = compute(
            Frequency::Weekly,
            at("2026-01-01"),
            at("2026-01-29"),
            &[day("2026-01-05")],
        );
        assert_eq!(p.progress, 25.0);
    }

    #[test]
    fn progress_is_not_capped_at_100() {
        let done = [day("2026-01-01"), day("2026-01-02"), day("2026-01-03")];
        let p = compute(Frequency::Daily, at("2026-01-01"), at("2026-01-03"), &done);
        assert_eq!(p.progress, 150.0);
    }

    #[test]
    fn once_is_zero_or_hundred_even_without_span() {
        // Start = Fälligkeit: `days_in_span` ist 0, ONCE darf trotzdem 100 % erreichen.
        let none = compute(Frequency::Once, at("2026-01-01"), at("2026-01-01"), &[]);
        let done = compute(
            Frequency::Once,
            at("2026-01-01"),
            at("2026-01-01"),
            &[day("2026-01-01")],
        );
        assert_eq!((none.progress, done.progress), (0.0, 100.0));
    }

    #[test]
    fn recurring_without_positive_span_is_zero() {
        let p = compute(
            Frequency::Daily,
            at("2026-01-02"),
            at("2026-01-01"),
            &[day("2026-01-01")],
        );
        assert_eq!(p.days_in_span, Some(-1));
        assert_eq!(p.progress, 0.0);
        assert_eq!(
            compute(Frequency::Daily, None, None, &[]).days_in_span,
            None
        );
    }

    #[test]
    fn interval_index_floors_like_java() {
        let created = at("2026-01-10");
        assert_eq!(
            interval_index(Frequency::Weekly, created, day("2026-01-10")),
            Some(0)
        );
        assert_eq!(
            interval_index(Frequency::Weekly, created, day("2026-01-16")),
            Some(0)
        );
        assert_eq!(
            interval_index(Frequency::Weekly, created, day("2026-01-17")),
            Some(1)
        );
        assert_eq!(
            interval_index(Frequency::Weekly, created, day("2026-01-09")),
            Some(-1)
        );
        assert_eq!(
            interval_index(Frequency::Once, created, day("2026-01-10")),
            None
        );
    }

    #[test]
    fn completion_rules() {
        let created = at("2026-01-01");
        let today = day("2026-01-20");
        let check = |freq, existing: &[NaiveDate], date| {
            check_completion(freq, created, existing, day(date), today)
        };

        assert_eq!(
            check(Frequency::Daily, &[], "2026-01-21"),
            Err("Ein Tag in der Zukunft kann nicht abgehakt werden")
        );
        assert_eq!(
            check(Frequency::Daily, &[], "2025-12-31"),
            Err("Das Datum liegt vor der Erstellung dieser Aufgabe")
        );
        assert_eq!(check(Frequency::Daily, &[], "2026-01-20"), Ok(()));
        assert_eq!(
            check(Frequency::Once, &[day("2026-01-02")], "2026-01-03"),
            Err("Dieser Task wurde bereits als erledigt markiert")
        );
        // Erneut abhaken desselben Tages ist idempotent, auch bei ONCE.
        assert_eq!(
            check(Frequency::Once, &[day("2026-01-02")], "2026-01-02"),
            Ok(())
        );
        // Woche 0 (01.-07.01.) ist schon belegt, Woche 1 nicht.
        let weekly = [day("2026-01-03")];
        assert_eq!(
            check(Frequency::Weekly, &weekly, "2026-01-06"),
            Err("Für dieses Frequenz-Intervall wurde bereits ein Tag abgehakt")
        );
        assert_eq!(check(Frequency::Weekly, &weekly, "2026-01-09"), Ok(()));
    }
}
