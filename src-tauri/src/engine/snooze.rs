//! Erteleme hedefleri ve "küçük adıma bölelim mi?" önerisi.

use chrono::{Duration, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::domain::DayProfile;
use crate::engine::daymap::{Window, awake_len, window_start};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SnoozeChoice {
    Min10,
    Min30,
    Evening,
    TomorrowPeak,
    NotToday,
}

fn wake_on(date: chrono::NaiveDate, p: &DayProfile) -> NaiveDateTime {
    date.and_time(
        NaiveTime::from_hms_opt(u32::from(p.wake_min / 60), u32::from(p.wake_min % 60), 0)
            .unwrap_or_default(),
    )
}

/// `now`'dan sonraki ilk kalkış anı.
pub fn next_wake(now: NaiveDateTime, p: &DayProfile) -> NaiveDateTime {
    let today = wake_on(now.date(), p);
    if today > now {
        today
    } else {
        today + Duration::days(1)
    }
}

/// İçinde bulunulan uyanık günün başladığı kalkış anı (`now`'dan önceki son kalkış).
pub fn current_wake(now: NaiveDateTime, p: &DayProfile) -> NaiveDateTime {
    let today = wake_on(now.date(), p);
    if today <= now {
        today
    } else {
        today - Duration::days(1)
    }
}

/// `now` hangi uyanık güne ait: uyanıkken son kalkışın günü, uyku saatlerinde yaklaşan gün
/// (arayüzdeki `awakeDayDate` ile aynı kural).
pub fn awake_day(now: NaiveDateTime, p: &DayProfile) -> chrono::NaiveDate {
    let cur = current_wake(now, p);
    if (now - cur).num_minutes() < i64::from(awake_len(p)) {
        cur.date()
    } else {
        next_wake(now, p).date()
    }
}

fn offset(p: &DayProfile, w: Window, fallback: u16) -> Duration {
    Duration::minutes(i64::from(window_start(p, w).unwrap_or(fallback)))
}

pub fn snooze_until(c: SnoozeChoice, now: NaiveDateTime, p: &DayProfile) -> NaiveDateTime {
    match c {
        SnoozeChoice::Min10 => now + Duration::minutes(10),
        SnoozeChoice::Min30 => now + Duration::minutes(30),
        SnoozeChoice::Evening => {
            let evening = window_start(p, Window::SecondWind)
                .map(|m| current_wake(now, p) + Duration::minutes(i64::from(m)));
            match evening {
                Some(t) if t > now => t,
                _ => now + Duration::hours(2),
            }
        }
        SnoozeChoice::TomorrowPeak => next_wake(now, p) + offset(p, Window::Peak, 150),
        SnoozeChoice::NotToday => next_wake(now, p) + Duration::minutes(90),
    }
}

/// "Bugünlük atla" için (atlanan gün, ertesi uyanık günün başlangıcı).
/// Uyku penceresinin ikinci yarısındaysak (erken kalkmış) yeni gün sayılır; ilk yarısındaysak hâlâ dünün günü.
pub fn skip_bounds(now: NaiveDateTime, p: &DayProfile) -> (chrono::NaiveDate, NaiveDateTime) {
    let cur = current_wake(now, p);
    let since = (now - cur).num_minutes();
    let len = i64::from(awake_len(p));
    let sleep_len = 1440 - len;
    if since >= len && since - len >= sleep_len / 2 {
        let today = cur + Duration::days(1);
        (today.date(), today + Duration::days(1))
    } else {
        (cur.date(), cur + Duration::days(1))
    }
}

/// Her 3. ertelemede (ilk adım yazılmamışsa) bölme önerilir.
pub fn offer_breakdown(snooze_count_before: u32, has_first_step: bool) -> bool {
    (snooze_count_before + 1).is_multiple_of(3) && !has_first_step
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Chronotype;
    use crate::engine::daymap::tests::p;
    use chrono::NaiveDateTime;

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn snooze_targets() {
        let pr = p("07:00", "23:00", Chronotype::Neither);
        let now = dt("2026-11-26 10:00");
        assert_eq!(
            snooze_until(SnoozeChoice::Min10, now, &pr),
            dt("2026-11-26 10:10")
        );
        assert_eq!(
            snooze_until(SnoozeChoice::Min30, now, &pr),
            dt("2026-11-26 10:30")
        );
        assert_eq!(
            snooze_until(SnoozeChoice::Evening, now, &pr),
            dt("2026-11-26 16:00")
        );
        assert_eq!(
            snooze_until(SnoozeChoice::TomorrowPeak, now, &pr),
            dt("2026-11-27 09:30")
        );
        assert_eq!(
            snooze_until(SnoozeChoice::NotToday, now, &pr),
            dt("2026-11-27 08:30")
        );
    }

    #[test]
    fn evening_fallback_two_hours() {
        let pr = p("07:00", "23:00", Chronotype::Neither);
        assert_eq!(
            snooze_until(SnoozeChoice::Evening, dt("2026-11-26 18:00"), &pr),
            dt("2026-11-26 20:00")
        );
    }

    #[test]
    fn after_midnight_next_wake_is_same_calendar_day() {
        let pr = p("09:00", "01:30", Chronotype::Neither);
        assert_eq!(
            snooze_until(SnoozeChoice::TomorrowPeak, dt("2026-11-27 00:30"), &pr),
            dt("2026-11-27 11:30")
        );
        assert_eq!(
            snooze_until(SnoozeChoice::NotToday, dt("2026-11-27 00:30"), &pr),
            dt("2026-11-27 10:30")
        );
    }

    #[test]
    fn breakdown_every_third_snooze_without_step() {
        assert!(!offer_breakdown(0, false));
        assert!(!offer_breakdown(1, false));
        assert!(offer_breakdown(2, false));
        assert!(!offer_breakdown(2, true));
        assert!(!offer_breakdown(3, false));
        assert!(offer_breakdown(5, false));
    }

    #[test]
    fn skip_day_for_early_riser_and_late_sleeper() {
        // kalkış 08:30, yatış 00:00 — 07:05'te erken kalkmış: gün yeni gün sayılır
        let pr = p("08:30", "00:00", Chronotype::Neither);
        let (day, next) = skip_bounds(dt("2026-11-26 07:05"), &pr);
        assert_eq!(day, dt("2026-11-26 00:00").date());
        assert_eq!(next, dt("2026-11-27 08:30"));
        // gece yarısından sonra hâlâ uyanık (yatış 01:30): önceki uyanık gün
        let late = p("09:00", "01:30", Chronotype::Neither);
        let (day, next) = skip_bounds(dt("2026-11-27 01:00"), &late);
        assert_eq!(day, dt("2026-11-26 00:00").date());
        assert_eq!(next, dt("2026-11-27 09:00"));
        // normal gündüz
        let (day, next) = skip_bounds(dt("2026-11-26 14:00"), &pr);
        assert_eq!(day, dt("2026-11-26 00:00").date());
        assert_eq!(next, dt("2026-11-27 08:30"));
        // gece 02:00, yatış 00:00: uyku penceresinin ilk yarısı → hâlâ dünün günü
        let (day, _) = skip_bounds(dt("2026-11-27 02:00"), &pr);
        assert_eq!(day, dt("2026-11-26 00:00").date());
    }

    #[test]
    fn awake_day_matches_the_frontend_rule() {
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        let day = |s: &str, p: &DayProfile| awake_day(at(s), p).to_string();
        // 08:30–00:00
        let a = crate::engine::daymap::tests::p("08:30", "00:00", Chronotype::Neither);
        assert_eq!(day("2026-11-29 12:00", &a), "2026-11-29");
        assert_eq!(day("2026-11-29 23:59", &a), "2026-11-29");
        assert_eq!(day("2026-11-30 03:00", &a), "2026-11-30");
        assert_eq!(day("2026-11-30 08:30", &a), "2026-11-30");
        // 08:00–02:00: gece 01:00 hâlâ dün
        let b = crate::engine::daymap::tests::p("08:00", "02:00", Chronotype::Neither);
        assert_eq!(day("2026-11-30 01:00", &b), "2026-11-29");
        assert_eq!(day("2026-11-30 03:00", &b), "2026-11-30");
        // 06:00–22:00: gece yarısından önceki uyku yarına aittir
        let c = crate::engine::daymap::tests::p("06:00", "22:00", Chronotype::Neither);
        assert_eq!(day("2026-11-29 23:00", &c), "2026-11-30");
    }
}
