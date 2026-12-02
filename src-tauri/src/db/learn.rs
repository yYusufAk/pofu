//! Öğrenen saatlerin verisi: pop-up cevapları ve kendiliğinden başlanan/bitirilen işler.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::clock::LocalClock;
use crate::domain::{DayProfile, Difficulty};
use crate::engine::daymap::minutes_since_wake;
use crate::engine::learn::{Event, HISTORY_DAYS, Learned};
use crate::engine::snooze::current_wake;
use crate::error::{AppError, AppResult};

const DAY: i64 = 86_400;
/// Kendiliğinden (pop-up'sız) başlanan ya da bitirilen iş, pop-up cevabının yarısı kadar sayılır.
const SELF_WEIGHT: f64 = 0.5;
/// Pop-up cevabıyla aynı anda oluşan kayıt ikinci kez sayılmaz.
const SAME_MOMENT_SECS: i64 = 120;

/// `day_profile.learned_json` içeriği.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LearnState {
    /// Zirve penceresinin öğrenilmiş kayması (dakika).
    #[serde(default)]
    pub shift: i16,
    /// Bundan önceki kayıtlar sayılmaz (sıfırlama anı).
    #[serde(default)]
    pub since: i64,
}

pub fn state(conn: &Connection) -> AppResult<LearnState> {
    let raw: Option<Option<String>> = conn
        .query_row(
            "SELECT learned_json FROM day_profile WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

pub fn save_state(conn: &Connection, s: LearnState) -> AppResult<()> {
    let json = serde_json::to_string(&s).map_err(|e| AppError::Other(e.to_string()))?;
    conn.execute(
        "UPDATE day_profile SET learned_json=?1 WHERE id = 1",
        [json],
    )?;
    Ok(())
}

/// Öğrenileni siler: gün haritası başlangıç hâline döner, eski kayıtlar bir daha sayılmaz.
pub fn reset(conn: &Connection, now: i64) -> AppResult<()> {
    save_state(
        conn,
        LearnState {
            shift: 0,
            since: now,
        },
    )
}

pub fn events(
    conn: &Connection,
    clk: &dyn LocalClock,
    p: &DayProfile,
    now: i64,
) -> AppResult<Vec<Event>> {
    let since = state(conn)?.since.max(now - HISTORY_DAYS * DAY);
    let mut out = Vec::new();
    let mut push = |at: i64, difficulty: i64, success: bool, weight: f64| {
        let local = clk.to_local(at);
        out.push(Event {
            at,
            slot: usize::from(minutes_since_wake(p, local.time()) / 60),
            difficulty: Difficulty::from_i64(difficulty),
            success,
            weight,
            day: current_wake(local, p).date(),
        });
    };
    // Pop-up cevapları (gösterildiği an sayılır: doğru zamanda mı sorduk?)
    let mut stmt = conn.prepare(
        "SELECT n.shown_at, n.action, t.difficulty FROM nudges n JOIN tasks t ON t.id = n.ref_id
         WHERE n.kind='task' AND n.deleted_at IS NULL AND n.shown_at >= ?1
           AND n.action IN ('done','started','snooze','not_today')",
    )?;
    let mut rows = stmt.query([since])?;
    while let Some(r) = rows.next()? {
        let action: String = r.get(1)?;
        push(
            r.get(0)?,
            r.get(2)?,
            matches!(action.as_str(), "done" | "started"),
            1.0,
        );
    }
    // Kendiliğinden başlanan odaklar ve bitirilen işler (aynı anda pop-up cevabı yoksa)
    let mut stmt = conn.prepare(
        "SELECT f.started_at, t.difficulty FROM focus_sessions f JOIN tasks t ON t.id = f.task_id
         WHERE f.phase='work' AND f.deleted_at IS NULL AND f.started_at >= ?1
           AND (f.outcome IS NULL OR f.outcome != 'manual')
           AND NOT EXISTS (SELECT 1 FROM nudges n WHERE n.ref_id = t.id AND n.action IN ('started','done') AND ABS(n.action_at - f.started_at) <= ?2)
           AND NOT EXISTS (SELECT 1 FROM focus_sessions g WHERE g.task_id = f.task_id AND g.id != f.id AND g.started_at < f.started_at AND f.started_at - COALESCE(g.ended_at, f.started_at) <= ?2)
         UNION ALL
         SELECT t.completed_at, t.difficulty FROM tasks t
         WHERE t.status='done' AND t.completed_at >= ?1
           AND NOT EXISTS (SELECT 1 FROM nudges n WHERE n.ref_id = t.id AND n.action IN ('started','done') AND ABS(n.action_at - t.completed_at) <= ?2)",
    )?;
    let mut rows = stmt.query(params![since, SAME_MOMENT_SECS])?;
    while let Some(r) = rows.next()? {
        push(r.get(0)?, r.get(1)?, true, SELF_WEIGHT);
    }
    Ok(out)
}

pub fn learned(
    conn: &Connection,
    clk: &dyn LocalClock,
    p: &DayProfile,
    now: i64,
) -> AppResult<Learned> {
    Ok(Learned::build(&events(conn, clk, p, now)?, p, now))
}

/// Öğrenilmiş kaymayı yeniden hesaplar. `enabled` değilse harita başlangıç hâline döner. Değiştiyse true.
pub fn refresh_shift(
    conn: &Connection,
    clk: &dyn LocalClock,
    p: &DayProfile,
    enabled: bool,
    now: i64,
) -> AppResult<bool> {
    let old = state(conn)?;
    let shift = if enabled {
        learned(conn, clk, p, now)?.best_shift(p)
    } else {
        0
    };
    if shift == old.shift {
        return Ok(false);
    }
    save_state(conn, LearnState { shift, ..old })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::UtcClock;
    use crate::db::{self, focus, profile, tasks};
    use crate::domain::{Chronotype, NewTask};
    use crate::engine::focus::Phase;

    // 2026-11-29 00:00 UTC
    const D0: i64 = 1_795_910_400;

    fn setup() -> (Connection, DayProfile) {
        let c = db::open_in_memory().unwrap();
        let p = DayProfile {
            wake_min: 8 * 60,
            sleep_min: 0,
            rmeq_score: 14,
            chronotype: Chronotype::Neither,
            learned_shift_min: 0,
        };
        profile::save_profile(&c, &p, D0).unwrap();
        (c, p)
    }

    fn task(c: &Connection, d: Difficulty) -> String {
        tasks::create(
            c,
            NewTask {
                title: "iş".into(),
                difficulty: d,
                due_at: None,
            },
            D0,
        )
        .unwrap()
        .id
    }

    fn answer(c: &Connection, task: &str, at: i64, action: &str) {
        let n = profile::log_nudge_shown(c, "task", task, at).unwrap();
        profile::log_nudge_action(c, &n, action, at + 5).unwrap();
    }

    #[test]
    fn popup_answers_become_events() {
        let (c, p) = setup();
        let hard = task(&c, Difficulty::Hard);
        answer(&c, &hard, D0 + 11 * 3600, "started"); // kalkıştan 3 saat sonra
        answer(&c, &hard, D0 + 15 * 3600, "snooze");
        answer(&c, &hard, D0 + 16 * 3600, "delete"); // sayılmaz
        profile::log_nudge_shown(&c, "task", &hard, D0 + 17 * 3600).unwrap(); // cevapsız: sayılmaz
        let e = events(&c, &UtcClock, &p, D0 + 20 * 3600).unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(
            (e[0].slot, e[0].success, e[0].difficulty),
            (3, true, Difficulty::Hard)
        );
        assert_eq!((e[1].slot, e[1].success), (7, false));
    }

    #[test]
    fn self_started_work_counts_half_and_only_once() {
        let (c, p) = setup();
        let a = task(&c, Difficulty::Medium);
        // Bugün listesinden başladı, hemen ardından "devam" dedi → tek başlangıç
        focus::start(&c, Some(&a), "iş", Phase::Work, 1500, D0 + 10 * 3600).unwrap();
        focus::end_active(&c, "continue", D0 + 10 * 3600 + 1500).unwrap();
        focus::start(&c, Some(&a), "iş", Phase::Work, 1500, D0 + 10 * 3600 + 1510).unwrap();
        focus::end_active(&c, "stopped", D0 + 10 * 3600 + 3000).unwrap();
        // Pop-up'tan "Başladım" ile açılan odak ikinci kez sayılmaz
        let b = task(&c, Difficulty::Easy);
        answer(&c, &b, D0 + 12 * 3600, "started");
        focus::start(&c, Some(&b), "iş", Phase::Work, 1500, D0 + 12 * 3600 + 6).unwrap();
        // Listeden tamamladı
        let k = task(&c, Difficulty::Easy);
        tasks::complete(&c, &k, D0 + 13 * 3600).unwrap();
        let e = events(&c, &UtcClock, &p, D0 + 20 * 3600).unwrap();
        let weights: Vec<f64> = e.iter().map(|x| x.weight).collect();
        assert_eq!(weights, [1.0, 0.5, 0.5]);
        assert!(e.iter().all(|x| x.success));
    }

    #[test]
    fn night_owl_hours_belong_to_the_previous_day() {
        let (c, p) = setup();
        let a = task(&c, Difficulty::Easy);
        answer(&c, &a, D0 + 24 * 3600 + 1800, "done"); // 00:30 → kalkıştan 16,5 sa sonra
        let e = events(&c, &UtcClock, &p, D0 + 30 * 3600).unwrap();
        assert_eq!(e[0].slot, 16);
        assert_eq!(e[0].day.to_string(), "2026-11-29");
    }

    #[test]
    fn reset_forgets_the_past_and_disabling_restores_the_map() {
        let (c, p) = setup();
        let a = task(&c, Difficulty::Hard);
        for i in 0..20 {
            let day = D0 - i * DAY;
            answer(&c, &a, day + 11 * 3600 + 1800, "snooze");
            answer(&c, &a, day + 12 * 3600, "snooze");
            answer(&c, &a, day + 14 * 3600 + 1800, "started");
            answer(&c, &a, day + 15 * 3600, "done");
        }
        let now = D0 + 20 * 3600;
        assert!(refresh_shift(&c, &UtcClock, &p, true, now).unwrap());
        let shift = state(&c).unwrap().shift;
        assert!(shift > 0);
        assert_eq!(
            profile::get_profile(&c).unwrap().unwrap().learned_shift_min,
            shift
        );
        // Profil saatleri kaydedilince öğrenilen kaybolmaz
        profile::save_profile(&c, &p, now).unwrap();
        assert_eq!(state(&c).unwrap().shift, shift);
        assert!(!refresh_shift(&c, &UtcClock, &p, true, now).unwrap());
        assert!(refresh_shift(&c, &UtcClock, &p, false, now).unwrap());
        assert_eq!(state(&c).unwrap().shift, 0);
        reset(&c, now).unwrap();
        assert!(events(&c, &UtcClock, &p, now).unwrap().is_empty());
        assert!(!refresh_shift(&c, &UtcClock, &p, true, now).unwrap());
    }
}
