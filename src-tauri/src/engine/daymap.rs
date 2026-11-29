//! Kişisel gün haritası: kalkıştan itibaren dakikalarla pencereler.

use chrono::{NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::domain::DayProfile;
use crate::engine::chronotype::peak_shift_min;
use crate::engine::learn::MAX_SHIFT_MIN;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Window {
    WarmUp,
    Peak,
    Neutral,
    Dip,
    SecondWind,
    WindDown,
    Quiet,
}

/// `[start, end)`, kalkıştan itibaren dakika.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowSpan {
    pub window: Window,
    pub start: u16,
    pub end: u16,
}

const WIND_DOWN: i32 = 120;
/// Zirve penceresi, kalkıştan itibaren dakika (kronotip ve öğrenme kaydırır).
const PEAK_START: i32 = 150;
const PEAK_END: i32 = 330;

/// Kronotipe göre zirve aralığı (öğrenilmiş kayma olmadan), kalkıştan itibaren dakika.
pub fn peak_range(c: &crate::domain::Chronotype) -> (i32, i32) {
    let s = peak_shift_min(c);
    (PEAK_START + s, PEAK_END + s)
}

/// Kalkış/yatış saatleri geçerli mi: ikisi de gün içinde ve birbirinden farklı.
pub fn validate_times(wake_min: u16, sleep_min: u16) -> crate::error::AppResult<()> {
    if wake_min >= 1440 || sleep_min >= 1440 || wake_min == sleep_min {
        return Err(crate::error::AppError::Validation("wake/sleep".into()));
    }
    Ok(())
}

/// Uyanık kalınan süre (dakika). Kalkış = yatış girilirse 24 saat kabul edilir.
pub fn awake_len(p: &DayProfile) -> u16 {
    let len = (p.sleep_min as i32 - p.wake_min as i32).rem_euclid(1440);
    if len == 0 { 1440 } else { len as u16 }
}

pub fn spans(p: &DayProfile) -> Vec<WindowSpan> {
    let len = awake_len(p) as i32;
    let s = peak_shift_min(&p.chronotype)
        + i32::from(p.learned_shift_min).clamp(-MAX_SHIFT_MIN, MAX_SHIFT_MIN);
    let limit = (len - WIND_DOWN).max(0);
    let raw = [
        (Window::WarmUp, 0, 90),
        (Window::Peak, PEAK_START + s, PEAK_END + s),
        (Window::Dip, 420 + s, 540 + s),
        (Window::SecondWind, 540 + s, 720 + s),
    ];
    let mut out = Vec::new();
    let mut cursor = 0;
    for (w, a, b) in raw {
        let (a, b) = (a.clamp(cursor, limit), b.clamp(cursor, limit));
        if b <= a {
            continue;
        }
        if a > cursor {
            out.push(WindowSpan {
                window: Window::Neutral,
                start: cursor as u16,
                end: a as u16,
            });
        }
        out.push(WindowSpan {
            window: w,
            start: a as u16,
            end: b as u16,
        });
        cursor = b;
    }
    if cursor < limit {
        out.push(WindowSpan {
            window: Window::Neutral,
            start: cursor as u16,
            end: limit as u16,
        });
    }
    out.push(WindowSpan {
        window: Window::WindDown,
        start: limit as u16,
        end: len as u16,
    });
    out
}

/// Bir saatin kalkıştan itibaren kaç dakika sonra olduğu.
pub fn minutes_since_wake(p: &DayProfile, t: NaiveTime) -> u16 {
    let now = (t.hour() * 60 + t.minute()) as i32;
    (now - p.wake_min as i32).rem_euclid(1440) as u16
}

pub fn window_at(p: &DayProfile, t: NaiveTime) -> Window {
    let m = minutes_since_wake(p, t);
    spans(p)
        .into_iter()
        .find(|s| m >= s.start && m < s.end)
        .map_or(Window::Quiet, |s| s.window)
}

/// Pencerenin ilk başladığı dakika (kalkıştan itibaren); haritada yoksa None.
pub fn window_start(p: &DayProfile, w: Window) -> Option<u16> {
    spans(p)
        .into_iter()
        .find(|s| s.window == w)
        .map(|s| s.start)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::{Chronotype, DayProfile};
    use chrono::NaiveTime;

    pub fn hm(s: &str) -> u16 {
        let (h, m) = s.split_once(':').unwrap();
        h.parse::<u16>().unwrap() * 60 + m.parse::<u16>().unwrap()
    }

    pub fn p(wake: &str, sleep: &str, c: Chronotype) -> DayProfile {
        DayProfile {
            wake_min: hm(wake),
            sleep_min: hm(sleep),
            rmeq_score: 14,
            chronotype: c,
            learned_shift_min: 0,
        }
    }

    fn t(s: &str) -> NaiveTime {
        NaiveTime::parse_from_str(s, "%H:%M").unwrap()
    }

    #[test]
    fn validate_times_rejects_equal_and_out_of_range() {
        assert!(validate_times(420, 1380).is_ok());
        assert!(validate_times(540, 90).is_ok());
        assert!(validate_times(420, 420).is_err());
        assert!(validate_times(1440, 60).is_err());
        assert!(validate_times(60, 1500).is_err());
    }

    #[test]
    fn neutral_day_windows() {
        let pr = p("07:00", "23:00", Chronotype::Neither);
        for (time, w) in [
            ("07:30", Window::WarmUp),
            ("09:00", Window::Neutral),
            ("10:00", Window::Peak),
            ("13:00", Window::Neutral),
            ("15:00", Window::Dip),
            ("17:00", Window::SecondWind),
            ("20:00", Window::Neutral),
            ("22:00", Window::WindDown),
            ("02:00", Window::Quiet),
        ] {
            assert_eq!(window_at(&pr, t(time)), w, "{time}");
        }
    }

    #[test]
    fn evening_type_shifts_peak() {
        let pr = p("07:00", "23:00", Chronotype::DefinitelyEvening);
        assert_eq!(window_at(&pr, t("10:00")), Window::Neutral);
        assert_eq!(window_at(&pr, t("12:00")), Window::Peak);
        assert_eq!(window_at(&pr, t("17:00")), Window::Dip);
    }

    #[test]
    fn sleep_after_midnight() {
        let pr = p("09:00", "01:30", Chronotype::Neither);
        assert_eq!(awake_len(&pr), 990);
        assert_eq!(window_at(&pr, t("00:30")), Window::WindDown);
        assert_eq!(window_at(&pr, t("01:45")), Window::Quiet);
        assert_eq!(window_at(&pr, t("12:00")), Window::Peak);
    }

    #[test]
    fn short_day_clamps_without_overlap() {
        let pr = p("07:00", "15:00", Chronotype::DefinitelyEvening);
        let s = spans(&pr);
        assert_eq!(s.first().unwrap().start, 0);
        assert_eq!(s.last().unwrap().end, 480);
        assert!(
            s.windows(2)
                .all(|w| w[0].end == w[1].start && w[0].start < w[0].end)
        );
        assert_eq!(window_at(&pr, t("14:30")), Window::WindDown);
    }

    #[test]
    fn spans_are_contiguous_for_many_profiles() {
        for (w, sl) in [
            ("05:00", "21:00"),
            ("10:30", "03:00"),
            ("07:00", "08:30"),
            ("06:00", "06:00"),
        ] {
            for c in [
                Chronotype::DefinitelyMorning,
                Chronotype::Neither,
                Chronotype::DefinitelyEvening,
            ] {
                let pr = p(w, sl, c);
                let s = spans(&pr);
                let len = awake_len(&pr);
                assert_eq!(s.first().map(|x| x.start), Some(0), "{w}-{sl}");
                assert_eq!(s.last().map(|x| x.end), Some(len), "{w}-{sl}");
                assert!(
                    s.windows(2)
                        .all(|x| x[0].end == x[1].start && x[0].start < x[0].end),
                    "{w}-{sl}"
                );
            }
        }
    }

    #[test]
    fn window_start_offsets() {
        let pr = p("07:00", "23:00", Chronotype::Neither);
        assert_eq!(window_start(&pr, Window::Peak), Some(150));
        assert_eq!(window_start(&pr, Window::SecondWind), Some(540));
        assert_eq!(window_start(&pr, Window::Quiet), None);
    }

    #[test]
    fn learned_shift_moves_the_peak_at_most_two_hours() {
        let mut a = p("08:00", "00:00", Chronotype::Neither);
        let base = window_start(&a, Window::Peak).unwrap();
        a.learned_shift_min = 60;
        assert_eq!(window_start(&a, Window::Peak).unwrap(), base + 60);
        a.learned_shift_min = 600;
        assert_eq!(window_start(&a, Window::Peak).unwrap(), base + 120);
        // Pencereler hâlâ kesintisiz ve günün tamamını kaplar
        for shift in [-120, -60, 0, 60, 120] {
            a.learned_shift_min = shift;
            let v = spans(&a);
            assert_eq!(v[0].start, 0);
            assert_eq!(v.last().unwrap().end, awake_len(&a));
            assert!(v.windows(2).all(|w| w[0].end == w[1].start));
        }
    }
}
