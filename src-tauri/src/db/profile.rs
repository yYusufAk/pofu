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
        save_settings(&c, &Settings { intensity: Intensity::Calm, sound_enabled: false, quiet_until: Some(NOW) }).unwrap();
        assert_eq!(get_settings(&c).unwrap().intensity, Intensity::Calm);
    }

    #[test]
    fn profile_roundtrip() {
        let c = db::open_in_memory().unwrap();
        assert_eq!(get_profile(&c).unwrap(), None);
        let p = DayProfile { wake_min: 420, sleep_min: 1380, rmeq_score: 14, chronotype: Chronotype::Neither };
        save_profile(&c, &p, NOW).unwrap();
        save_profile(&c, &p, NOW + 1).unwrap();
        assert_eq!(get_profile(&c).unwrap(), Some(p));
    }

    #[test]
    fn nudge_count_since() {
        let c = db::open_in_memory().unwrap();
        log_nudge_shown(&c, "t1", NOW - 1000).unwrap();
        let id = log_nudge_shown(&c, "t1", NOW + 10).unwrap();
        log_nudge_shown(&c, "t1", NOW + 20).unwrap();
        log_nudge_shown(&c, "t2", NOW + 30).unwrap();
        log_nudge_action(&c, &id, "done", NOW + 40).unwrap();
        assert_eq!(nudges_shown_since(&c, "t1", NOW).unwrap(), 2);
    }
}
