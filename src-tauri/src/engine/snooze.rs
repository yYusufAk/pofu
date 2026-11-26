//! Erteleme hedefleri ve "küçük adıma bölelim mi?" önerisi.

use chrono::{Duration, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::domain::DayProfile;
use crate::engine::daymap::{Window, window_start};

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
}
