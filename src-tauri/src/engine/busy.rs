//! Müsait olunmayan zamanlar: haftalık dolu saatler ve elle verilen "şu kadar müsait değilim".

use chrono::{Datelike, Duration, NaiveDateTime, NaiveTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

const DAY_MIN: u16 = 1440;

/// Haftanın bir gününde `[from, to)` dakika aralığı. `day` 0 = Pazartesi. Geceyi aşan aralık iki güne bölünür.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct BusyRange {
    pub day: u8,
    pub from: u16,
    pub to: u16,
}

/// Doğrular, sıralar, çakışan ve bitişik aralıkları birleştirir.
pub fn normalize(ranges: &[BusyRange]) -> AppResult<Vec<BusyRange>> {
    if ranges
        .iter()
        .any(|r| r.day > 6 || r.from >= r.to || r.to > DAY_MIN)
    {
        return Err(AppError::Validation("busy range".into()));
    }
    let mut v = ranges.to_vec();
    v.sort();
    let mut out: Vec<BusyRange> = Vec::with_capacity(v.len());
    for r in v {
        match out.last_mut() {
            Some(l) if l.day == r.day && r.from <= l.to => l.to = l.to.max(r.to),
            _ => out.push(r),
        }
    }
    Ok(out)
}

/// Şu an dolu saatteyse bittiği an (gece yarısını aşan bitişik aralıklar zincirlenir).
pub fn busy_until(ranges: &[BusyRange], now: NaiveDateTime) -> Option<NaiveDateTime> {
    let mut end = None;
    let mut cur = now;
    // Bir haftadan uzun zincir olmaz (bütün hafta doluysa bir hafta sonrası döner).
    for _ in 0..8 {
        let day = u8::try_from(cur.weekday().num_days_from_monday()).unwrap_or(0);
        let minute = u16::try_from(cur.hour() * 60 + cur.minute()).unwrap_or(0);
        let Some(r) = ranges
            .iter()
            .find(|r| r.day == day && r.from <= minute && minute < r.to)
        else {
            break;
        };
        let next = cur.date().and_time(NaiveTime::MIN) + Duration::minutes(i64::from(r.to));
        end = Some(next);
        cur = next;
    }
    end
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MuteSource {
    /// Elle: "2 saat müsait değilim".
    Manual,
    /// Haftalık dolu saatler.
    Schedule,
}

/// Elle susturma ve haftalık dolu saatten hangisi daha geç bitiyorsa o. `off_until`: dolu saat bu ana kadar yok sayılır
/// ("şimdi müsaitim" denmiş).
pub fn muted_until(
    manual: Option<i64>,
    schedule: Option<i64>,
    off_until: Option<i64>,
    now: i64,
) -> Option<(i64, MuteSource)> {
    let manual = manual.filter(|m| *m > now);
    let schedule = schedule.filter(|s| *s > now && off_until.is_none_or(|o| o <= now));
    match (manual, schedule) {
        (Some(m), Some(s)) if s > m => Some((s, MuteSource::Schedule)),
        (Some(m), _) => Some((m, MuteSource::Manual)),
        (None, Some(s)) => Some((s, MuteSource::Schedule)),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(day: u8, from: u16, to: u16) -> BusyRange {
        BusyRange { day, from, to }
    }
    // 2026-11-30 Pazartesi
    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn overlapping_ranges_merge_and_bad_ones_are_rejected() {
        let v = normalize(&[
            r(1, 600, 660),
            r(0, 600, 700),
            r(0, 540, 610),
            r(0, 700, 720),
        ]);
        assert_eq!(v.unwrap(), [r(0, 540, 720), r(1, 600, 660)]);
        for bad in [r(7, 0, 10), r(0, 10, 10), r(0, 20, 10), r(0, 0, 1441)] {
            assert!(normalize(&[bad]).is_err(), "{bad:?}");
        }
        assert!(normalize(&[r(0, 0, 1440)]).is_ok());
    }

    #[test]
    fn busy_only_inside_the_marked_hours_of_that_day() {
        let v = [r(0, 9 * 60, 12 * 60), r(2, 13 * 60, 15 * 60)];
        assert_eq!(busy_until(&v, at("2026-11-30 08:59")), None);
        assert_eq!(
            busy_until(&v, at("2026-11-30 09:00")),
            Some(at("2026-11-30 12:00"))
        );
        assert_eq!(busy_until(&v, at("2026-11-30 12:00")), None);
        assert_eq!(busy_until(&v, at("2026-12-01 10:00")), None);
        assert_eq!(
            busy_until(&v, at("2026-12-02 14:59")),
            Some(at("2026-12-02 15:00"))
        );
    }

    #[test]
    fn ranges_continue_over_midnight_and_the_week_end() {
        // Pazar 22:00–24:00 + Pazartesi 00:00–02:00
        let v = [r(6, 22 * 60, 1440), r(0, 0, 120)];
        assert_eq!(
            busy_until(&v, at("2026-11-29 23:00")),
            Some(at("2026-11-30 02:00"))
        );
        let all: Vec<_> = (0..7).map(|d| r(d, 0, 1440)).collect();
        assert!(busy_until(&all, at("2026-11-30 10:00")).unwrap() > at("2026-12-06 00:00"));
    }

    #[test]
    fn the_later_end_wins_and_override_cancels_only_the_schedule() {
        use MuteSource::{Manual, Schedule};
        assert_eq!(muted_until(None, None, None, 100), None);
        assert_eq!(muted_until(Some(90), None, None, 100), None);
        assert_eq!(muted_until(Some(200), None, None, 100), Some((200, Manual)));
        assert_eq!(
            muted_until(Some(200), Some(300), None, 100),
            Some((300, Schedule))
        );
        assert_eq!(
            muted_until(Some(400), Some(300), None, 100),
            Some((400, Manual))
        );
        assert_eq!(muted_until(None, Some(300), Some(300), 100), None);
        assert_eq!(
            muted_until(Some(200), Some(300), Some(300), 100),
            Some((200, Manual))
        );
        // Önceki dolu saatin iptali sonrakini etkilemez
        assert_eq!(
            muted_until(None, Some(900), Some(300), 500),
            Some((900, Schedule))
        );
    }
}
