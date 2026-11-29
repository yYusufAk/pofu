use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use super::learn::LearnState;
use crate::domain::{DayProfile, Settings};
use crate::engine::busy::normalize;
use crate::engine::chronotype::classify;
use crate::error::{AppError, AppResult};

pub fn get_profile(conn: &Connection) -> AppResult<Option<DayProfile>> {
    Ok(conn
        .query_row(
            "SELECT wake_min, sleep_min, rmeq_score, learned_json FROM day_profile WHERE id = 1",
            [],
            |r| {
                let score: u8 = r.get(2)?;
                let learned: Option<String> = r.get(3)?;
                Ok(DayProfile {
                    wake_min: r.get(0)?,
                    sleep_min: r.get(1)?,
                    rmeq_score: score,
                    chronotype: classify(score),
                    learned_shift_min: learned
                        .and_then(|j| serde_json::from_str::<LearnState>(&j).ok())
                        .map_or(0, |l| l.shift),
                })
            },
        )
        .optional()?)
}

pub fn save_profile(conn: &Connection, p: &DayProfile, now: i64) -> AppResult<()> {
    conn.execute(
        "INSERT INTO day_profile (id, wake_min, sleep_min, rmeq_score, updated_at) VALUES (1, ?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET wake_min=excluded.wake_min, sleep_min=excluded.sleep_min, rmeq_score=excluded.rmeq_score, updated_at=excluded.updated_at",
        params![p.wake_min, p.sleep_min, p.rmeq_score, now],
    )?;
    Ok(())
}

pub fn get_settings(conn: &Connection) -> AppResult<Settings> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'settings'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(s) => serde_json::from_str(&s).map_err(|e| AppError::Other(e.to_string())),
        None => Ok(Settings::default()),
    }
}

/// Arayüzden gelen ayarları kaydeder; dolu saatleri doğrular ve birleştirir. Anlık müsaitlik (`quiet_until`,
/// `busy_off_until`) DB'deki hâliyle korunur: arayüzdeki kopya eskimiş olabilir.
pub fn save_settings_from_ui(conn: &Connection, s: &Settings) -> AppResult<()> {
    let cur = get_settings(conn).unwrap_or_else(|_| s.clone());
    save_settings(
        conn,
        &Settings {
            quiet_until: cur.quiet_until,
            busy_off_until: cur.busy_off_until,
            busy: normalize(&s.busy)?,
            ..s.clone()
        },
    )
}

pub fn save_settings(conn: &Connection, s: &Settings) -> AppResult<()> {
    let json = serde_json::to_string(s).map_err(|e| AppError::Other(e.to_string()))?;
    conn.execute("INSERT INTO settings (key, value) VALUES ('settings', ?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [json])?;
    Ok(())
}

/// `kind`: "task" veya "reminder".
pub fn log_nudge_shown(conn: &Connection, kind: &str, ref_id: &str, now: i64) -> AppResult<String> {
    let id = Uuid::now_v7().to_string();
    conn.execute(
        "INSERT INTO nudges (id, kind, ref_id, shown_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4, ?4)",
        params![id, kind, ref_id, now],
    )?;
    Ok(id)
}

pub fn log_nudge_action(
    conn: &Connection,
    nudge_id: &str,
    action: &str,
    now: i64,
) -> AppResult<()> {
    conn.execute(
        "UPDATE nudges SET action=?2, action_at=?3, updated_at=?3 WHERE id=?1",
        params![nudge_id, action, now],
    )?;
    Ok(())
}

pub fn nudges_shown_since(conn: &Connection, task_id: &str, since: i64) -> AppResult<u32> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM nudges WHERE ref_id=?1 AND shown_at >= ?2 AND deleted_at IS NULL AND (action IS NULL OR action != 'busy')",
        params![task_id, since],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::domain::{Chronotype, DayProfile, Intensity, Settings};

    const NOW: i64 = 1_764_000_000;

    #[test]
    fn settings_default_is_insistent() {
        let c = db::open_in_memory().unwrap();
        let s = get_settings(&c).unwrap();
        assert_eq!(s.intensity, Intensity::Insistent);
        assert!(s.sound_enabled);
        assert_eq!(s.quiet_until, None);
        save_settings(
            &c,
            &Settings {
                intensity: Intensity::Calm,
                sound_enabled: false,
                quiet_until: Some(NOW),
                ..Settings::default()
            },
        )
        .unwrap();
        assert_eq!(get_settings(&c).unwrap().intensity, Intensity::Calm);
    }

    #[test]
    fn profile_roundtrip() {
        let c = db::open_in_memory().unwrap();
        assert_eq!(get_profile(&c).unwrap(), None);
        let p = DayProfile {
            wake_min: 420,
            sleep_min: 1380,
            rmeq_score: 14,
            chronotype: Chronotype::Neither,
            learned_shift_min: 0,
        };
        save_profile(&c, &p, NOW).unwrap();
        save_profile(&c, &p, NOW + 1).unwrap();
        assert_eq!(get_profile(&c).unwrap(), Some(p));
    }

    #[test]
    fn nudge_count_since() {
        let c = db::open_in_memory().unwrap();
        log_nudge_shown(&c, "task", "t1", NOW - 1000).unwrap();
        let id = log_nudge_shown(&c, "task", "t1", NOW + 10).unwrap();
        log_nudge_shown(&c, "task", "t1", NOW + 20).unwrap();
        log_nudge_shown(&c, "task", "t2", NOW + 30).unwrap();
        log_nudge_action(&c, &id, "done", NOW + 40).unwrap();
        assert_eq!(nudges_shown_since(&c, "t1", NOW).unwrap(), 2);
    }

    #[test]
    fn saving_from_the_ui_keeps_the_quiet_period() {
        let c = db::open_in_memory().unwrap();
        let mut s = get_settings(&c).unwrap();
        s.quiet_until = Some(5_000);
        save_settings(&c, &s).unwrap(); // tepsi: "1 saat sessiz"
        let mut stale = s.clone();
        stale.quiet_until = None;
        stale.sound_enabled = false;
        save_settings_from_ui(&c, &stale).unwrap(); // ayarlar ekranındaki eski kopya
        let got = get_settings(&c).unwrap();
        assert_eq!(got.quiet_until, Some(5_000));
        assert!(!got.sound_enabled);
    }

    #[test]
    fn settings_defaults_include_feel() {
        let c = db::open_in_memory().unwrap();
        c.execute(
            "INSERT INTO settings (key, value) VALUES ('settings', '{\"intensity\":\"calm\",\"soundEnabled\":false,\"quietUntil\":null}')",
            [],
        )
        .unwrap();
        let s = get_settings(&c).unwrap();
        assert!(s.mascot_enabled);
        assert_eq!(s.theme, crate::domain::Theme::System);
        assert!(!s.sound_enabled);
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            json.contains("\"mascotEnabled\":true") && json.contains("\"theme\":\"system\""),
            "{json}"
        );
    }

    #[test]
    fn busy_hours_are_merged_and_momentary_state_survives_a_ui_save() {
        use crate::engine::busy::BusyRange;
        let c = db::open_in_memory().unwrap();
        let mut s = Settings {
            quiet_until: Some(NOW),
            busy_off_until: Some(NOW + 5),
            ..Settings::default()
        };
        save_settings(&c, &s).unwrap();
        let r = |from, to| BusyRange { day: 2, from, to };
        s.quiet_until = None;
        s.busy_off_until = None;
        s.busy = vec![r(600, 700), r(540, 620)];
        save_settings_from_ui(&c, &s).unwrap();
        let got = get_settings(&c).unwrap();
        assert_eq!(got.busy, [r(540, 700)]);
        assert_eq!(
            (got.quiet_until, got.busy_off_until),
            (Some(NOW), Some(NOW + 5))
        );
        // Geçersiz aralık kaydı bozmaz
        s.busy = vec![r(700, 600)];
        assert!(save_settings_from_ui(&c, &s).is_err());
        assert_eq!(get_settings(&c).unwrap().busy, [r(540, 700)]);
        // "Müsait değilim" denen gösterim günlük sınırdan düşmez
        let n = log_nudge_shown(&c, "task", "t", NOW).unwrap();
        assert_eq!(nudges_shown_since(&c, "t", NOW).unwrap(), 1);
        log_nudge_action(&c, &n, "busy", NOW).unwrap();
        assert_eq!(nudges_shown_since(&c, "t", NOW).unwrap(), 0);
    }
}
