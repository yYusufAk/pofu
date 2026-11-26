//! İlerleme özeti: suçlamayan, uyanık güne göre sayan haftalık özet ve verimli saatler.

use std::collections::HashSet;

use chrono::{Datelike, Duration, Timelike};
use rusqlite::{Connection, ToSql};
use serde::Serialize;

use crate::clock::LocalClock;
use crate::domain::DayProfile;
use crate::engine::snooze::current_wake;
use crate::error::AppResult;

const DAY: i64 = 86_400;
const HOURS_WINDOW_DAYS: i64 = 28;
const RETENTION_WINDOW_DAYS: i64 = 30;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressSummary {
    pub week_tasks_done: u32,
    pub week_reminders_done: u32,
    pub week_reviews: u32,
    pub active_days_week: u8,
    /// Bu hafta hangi günler aktifti: bit0 = Pazartesi … bit6 = Pazar.
    pub active_days_mask: u8,
    pub hours: [u32; 24],
    pub retention_30d: Option<f64>,
    pub reviews_30d: u32,
    pub cards_total: u32,
}

fn count(conn: &Connection, sql: &str, p: &[&dyn ToSql]) -> AppResult<u32> {
    Ok(conn.query_row(sql, p, |r| r.get(0))?)
}

fn times(conn: &Connection, sql: &str, since: i64) -> AppResult<Vec<i64>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([since], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Yapılan işlerin anları (tamamlanan görevler + "Başladım" + hatırlatıcı "Tamam") — `since`'ten beri.
fn activity(conn: &Connection, since: i64) -> AppResult<Vec<i64>> {
    let mut v = times(
        conn,
        "SELECT completed_at FROM tasks WHERE deleted_at IS NULL AND status='done' AND completed_at >= ?1",
        since,
    )?;
    v.extend(times(
        conn,
        // Görev "Yaptım"ı zaten completed_at ile sayıldı; buradan sadece "Başladım" ve hatırlatıcı "Tamam".
        "SELECT action_at FROM nudges WHERE deleted_at IS NULL AND (action='started' OR (action='done' AND kind='reminder')) AND action_at >= ?1",
        since,
    )?);
    Ok(v)
}

pub fn summarize(
    conn: &Connection,
    clk: &dyn LocalClock,
    prof: &DayProfile,
    now: i64,
) -> AppResult<ProgressSummary> {
    let wake = current_wake(clk.to_local(now), prof);
    let monday_wake =
        wake - Duration::days(i64::from(wake.date().weekday().num_days_from_monday()));
    let week_start = clk.to_unix(monday_wake);

    let week_tasks_done = count(
        conn,
        "SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND status='done' AND completed_at >= ?1",
        &[&week_start],
    )?;
    let week_reminders_done = count(
        conn,
        "SELECT COUNT(*) FROM nudges WHERE deleted_at IS NULL AND kind='reminder' AND action='done' AND action_at >= ?1",
        &[&week_start],
    )?;
    let week_reviews = count(
        conn,
        "SELECT COUNT(*) FROM review_logs WHERE reviewed_at >= ?1",
        &[&week_start],
    )?;

    let mut week_events = activity(conn, week_start)?;
    week_events.extend(times(
        conn,
        "SELECT reviewed_at FROM review_logs WHERE reviewed_at >= ?1",
        week_start,
    )?);
    let days: HashSet<_> = week_events
        .iter()
        .map(|t| current_wake(clk.to_local(*t), prof).date())
        .collect();

    let mut hours = [0u32; 24];
    for t in activity(conn, now - HOURS_WINDOW_DAYS * DAY)? {
        hours[clk.to_local(t).hour() as usize] += 1;
    }

    let since30 = now - RETENTION_WINDOW_DAYS * DAY;
    let reviews_30d = count(
        conn,
        "SELECT COUNT(*) FROM review_logs WHERE reviewed_at >= ?1",
        &[&since30],
    )?;
    let mature = count(
        conn,
        "SELECT COUNT(*) FROM review_logs WHERE state_before='review' AND reviewed_at >= ?1",
        &[&since30],
    )?;
    let recalled = count(
        conn,
        "SELECT COUNT(*) FROM review_logs WHERE state_before='review' AND rating > 1 AND reviewed_at >= ?1",
        &[&since30],
    )?;
    let retention_30d = (mature > 0).then(|| f64::from(recalled) / f64::from(mature));
    let cards_total = count(
        conn,
        "SELECT COUNT(*) FROM cards WHERE deleted_at IS NULL",
        &[],
    )?;

    Ok(ProgressSummary {
        week_tasks_done,
        week_reminders_done,
        week_reviews,
        active_days_week: u8::try_from(days.len()).unwrap_or(7),
        active_days_mask: days.iter().fold(0u8, |m, d| m | (1 << d.weekday().num_days_from_monday())),
        hours,
        retention_30d,
        reviews_30d,
        cards_total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::UtcClock;
    use crate::db;
    use crate::db::{profile, tasks};
    use crate::domain::{Chronotype, DayProfile, Difficulty, NewTask};
    use chrono::NaiveDateTime;
    use rusqlite::params;

    fn u(s: &str) -> i64 {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M")
            .unwrap()
            .and_utc()
            .timestamp()
    }
    // kalkış 07:00, yatış 01:00 (gece yarısından sonra yatan)
    fn prof() -> DayProfile {
        DayProfile {
            wake_min: 420,
            sleep_min: 60,
            rmeq_score: 14,
            chronotype: Chronotype::Neither,
        }
    }
    fn done_task(c: &rusqlite::Connection, at: i64) {
        let t = tasks::create(
            c,
            NewTask {
                title: "x".into(),
                difficulty: Difficulty::Medium,
                due_at: None,
            },
            at - 60,
        )
        .unwrap();
        tasks::complete(c, &t.id, at).unwrap();
    }
    fn review_log(c: &rusqlite::Connection, state: &str, rating: u8, at: i64) {
        c.execute(
            "INSERT INTO review_logs (id, card_id, rating, state_before, elapsed_days, reviewed_at) VALUES (?1, 'k', ?2, ?3, 1.0, ?4)",
            params![uuid::Uuid::now_v7().to_string(), rating, state, at],
        )
        .unwrap();
    }
    const NOW: &str = "2026-11-26 12:00"; // Perşembe

    #[test]
    fn summary_empty_is_zeroes() {
        let c = db::open_in_memory().unwrap();
        let s = summarize(&c, &UtcClock, &prof(), u(NOW)).unwrap();
        assert_eq!(
            (
                s.week_tasks_done,
                s.week_reminders_done,
                s.week_reviews,
                s.active_days_week
            ),
            (0, 0, 0, 0)
        );
        assert_eq!(s.hours, [0; 24]);
        assert_eq!(s.active_days_mask, 0);
        assert_eq!(s.retention_30d, None);
        assert_eq!((s.reviews_30d, s.cards_total), (0, 0));
    }

    #[test]
    fn week_counts_awake_days() {
        let c = db::open_in_memory().unwrap();
        done_task(&c, u("2026-11-22 10:00")); // geçen pazar: sayılmaz
        done_task(&c, u("2026-11-23 06:30")); // pazartesi kalkıştan önce: hâlâ pazar gecesinin günü
        done_task(&c, u("2026-11-23 08:00")); // pazartesi
        done_task(&c, u("2026-11-25 10:00")); // çarşamba
        review_log(&c, "review", 3, u("2026-11-26 00:30")); // perşembe 00:30 → çarşambanın uyanık günü
        let n = profile::log_nudge_shown(&c, "reminder", "r1", u("2026-11-26 09:00")).unwrap();
        profile::log_nudge_action(&c, &n, "done", u("2026-11-26 09:01")).unwrap();
        let s = summarize(&c, &UtcClock, &prof(), u(NOW)).unwrap();
        assert_eq!(s.week_tasks_done, 2);
        assert_eq!(s.week_reviews, 1);
        assert_eq!(s.week_reminders_done, 1);
        assert_eq!(s.active_days_week, 3); // pzt, çar, per
        assert_eq!(s.active_days_mask, 0b0000_1101);
    }

    #[test]
    fn hours_bucketed_by_local_hour() {
        let c = db::open_in_memory().unwrap();
        done_task(&c, u("2026-11-24 10:15"));
        done_task(&c, u("2026-11-25 10:50"));
        let n = profile::log_nudge_shown(&c, "task", "t", u("2026-11-25 14:00")).unwrap();
        profile::log_nudge_action(&c, &n, "started", u("2026-11-25 14:05")).unwrap();
        let old = profile::log_nudge_shown(&c, "task", "t", u("2026-10-01 09:00")).unwrap();
        profile::log_nudge_action(&c, &old, "done", u("2026-10-01 09:01")).unwrap(); // 28 günden eski
        let s = summarize(&c, &UtcClock, &prof(), u(NOW)).unwrap();
        assert_eq!(s.hours[10], 2);
        assert_eq!(s.hours[14], 1);
        assert_eq!(s.hours[9], 0);
    }

    #[test]
    fn task_done_from_popup_counts_once() {
        let c = db::open_in_memory().unwrap();
        // pop-up'tan "Yaptım": görev tamamlanır VE nudge 'done' kaydı düşer — tek iş.
        done_task(&c, u("2026-11-25 16:10"));
        let n = profile::log_nudge_shown(&c, "task", "t", u("2026-11-25 16:09")).unwrap();
        profile::log_nudge_action(&c, &n, "done", u("2026-11-25 16:10")).unwrap();
        // hatırlatıcıda "Tamam" ise sayılır
        let r = profile::log_nudge_shown(&c, "reminder", "r", u("2026-11-25 17:00")).unwrap();
        profile::log_nudge_action(&c, &r, "done", u("2026-11-25 17:01")).unwrap();
        let s = summarize(&c, &UtcClock, &prof(), u(NOW)).unwrap();
        assert_eq!(s.hours[16], 1);
        assert_eq!(s.hours[17], 1);
    }

    #[test]
    fn retention_ignores_new_cards() {
        let c = db::open_in_memory().unwrap();
        review_log(&c, "new", 1, u("2026-11-25 10:00"));
        review_log(&c, "review", 3, u("2026-11-25 10:01"));
        review_log(&c, "review", 1, u("2026-11-25 10:02"));
        review_log(&c, "review", 4, u("2026-09-01 10:00")); // 30 günden eski
        let s = summarize(&c, &UtcClock, &prof(), u(NOW)).unwrap();
        assert_eq!(s.reviews_30d, 3);
        assert_eq!(s.retention_30d, Some(0.5));
    }
}
