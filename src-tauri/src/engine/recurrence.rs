//! Tekrarlayan hatırlatıcı kuralları: bir sonraki oluşum ve "haftada N kez" hedef planı.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

const DAY_MIN: u16 = 1440;
const ALL_DAYS: u8 = 0x7F;
const SCAN_DAYS: i64 = 400;

/// Gün maskesi: bit0 = Pazartesi … bit6 = Pazar. `weekday` 0 = Pazartesi. `nth` 1–4, 5 = ayın son o günü.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Rule {
    Interval {
        every_min: u32,
        from_min: u16,
        to_min: u16,
        days: u8,
    },
    Weekly {
        days: u8,
        times: Vec<u16>,
    },
    MonthlyDay {
        day: u8,
        time: u16,
    },
    MonthlyLast {
        time: u16,
    },
    MonthlyNthWeekday {
        nth: u8,
        weekday: u8,
        time: u16,
    },
    Yearly {
        month: u8,
        day: u8,
        time: u16,
    },
    Goal {
        per_week: u8,
    },
    /// Tek seferlik: belirli bir gün ve saatte bir kez.
    Once {
        year: u16,
        month: u8,
        day: u8,
        time: u16,
    },
}

fn invalid(what: &str) -> AppResult<()> {
    Err(AppError::Validation(format!("rule: {what}")))
}

fn valid_days(days: u8) -> bool {
    days != 0 && days & !ALL_DAYS == 0
}

pub fn validate(r: &Rule) -> AppResult<()> {
    let time_ok = |t: u16| t < DAY_MIN;
    match r {
        Rule::Interval {
            every_min,
            from_min,
            to_min,
            days,
        } => {
            if !(1..=u32::from(DAY_MIN)).contains(every_min) {
                return invalid("every_min");
            }
            if !time_ok(*from_min) || !time_ok(*to_min) {
                return invalid("window");
            }
            if !valid_days(*days) {
                return invalid("days");
            }
        }
        Rule::Weekly { days, times } => {
            if !valid_days(*days) {
                return invalid("days");
            }
            if times.is_empty() || !times.iter().all(|t| time_ok(*t)) {
                return invalid("times");
            }
        }
        Rule::MonthlyDay { day, time } => {
            if !(1..=31).contains(day) || !time_ok(*time) {
                return invalid("monthly day");
            }
        }
        Rule::MonthlyLast { time } => {
            if !time_ok(*time) {
                return invalid("time");
            }
        }
        Rule::MonthlyNthWeekday { nth, weekday, time } => {
            if !(1..=5).contains(nth) || *weekday > 6 || !time_ok(*time) {
                return invalid("nth weekday");
            }
        }
        Rule::Yearly { month, day, time } => {
            let max = (1..=12)
                .contains(month)
                .then(|| days_in_month(2028, u32::from(*month)));
            if max.is_none_or(|m| *day == 0 || u32::from(*day) > m) || !time_ok(*time) {
                return invalid("yearly date");
            }
        }
        Rule::Goal { per_week } => {
            if !(1..=7).contains(per_week) {
                return invalid("per_week");
            }
        }
        Rule::Once { .. } => {
            if once_at(r).is_none() {
                return invalid("once date");
            }
        }
    }
    Ok(())
}

/// Tek seferlik kuralın anı (geçersiz tarih/saatte None).
fn once_at(r: &Rule) -> Option<NaiveDateTime> {
    let Rule::Once {
        year,
        month,
        day,
        time,
    } = r
    else {
        return None;
    };
    if *time >= DAY_MIN {
        return None;
    }
    NaiveDate::from_ymd_opt(i32::from(*year), u32::from(*month), u32::from(*day))
        .map(|d| at(d, u32::from(*time)))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let first_next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap_or_default();
    first_next.pred_opt().map_or(28, |d| d.day())
}

fn day_bit(date: NaiveDate) -> u8 {
    1 << date.weekday().num_days_from_monday()
}

fn at(date: NaiveDate, min: u32) -> NaiveDateTime {
    date.and_time(NaiveTime::MIN) + Duration::minutes(i64::from(min))
}

/// `date` günü başlayan oluşumlar (gece yarısını aşan aralık pencereleri ertesi güne taşabilir).
fn occurrences_on(r: &Rule, date: NaiveDate) -> Vec<NaiveDateTime> {
    let dim = days_in_month(date.year(), date.month());
    match r {
        Rule::Interval {
            every_min,
            from_min,
            to_min,
            days,
        } => {
            if days & day_bit(date) == 0 || *every_min == 0 {
                return vec![];
            }
            let len = match (u32::from(*to_min) + u32::from(DAY_MIN) - u32::from(*from_min))
                % u32::from(DAY_MIN)
            {
                0 => u32::from(DAY_MIN),
                l => l,
            };
            (0..len)
                .step_by(*every_min as usize)
                .map(|off| at(date, u32::from(*from_min) + off))
                .collect()
        }
        Rule::Weekly { days, times } => {
            if days & day_bit(date) == 0 {
                return vec![];
            }
            let mut v: Vec<_> = times.iter().map(|t| at(date, u32::from(*t))).collect();
            v.sort();
            v
        }
        Rule::MonthlyDay { day, time } => {
            if date.day() == u32::from(*day).min(dim) {
                vec![at(date, u32::from(*time))]
            } else {
                vec![]
            }
        }
        Rule::MonthlyLast { time } => {
            if date.day() == dim {
                vec![at(date, u32::from(*time))]
            } else {
                vec![]
            }
        }
        Rule::MonthlyNthWeekday { nth, weekday, time } => {
            let same_weekday = date.weekday().num_days_from_monday() == u32::from(*weekday);
            let hit = match nth {
                5 => date.day() + 7 > dim,
                n => (date.day() - 1) / 7 + 1 == u32::from(*n),
            };
            if same_weekday && hit {
                vec![at(date, u32::from(*time))]
            } else {
                vec![]
            }
        }
        Rule::Yearly { month, day, time } => {
            let target = u32::from(*day).min(dim);
            if date.month() == u32::from(*month) && date.day() == target {
                vec![at(date, u32::from(*time))]
            } else {
                vec![]
            }
        }
        Rule::Goal { .. } => vec![],
        Rule::Once { .. } => once_at(r)
            .filter(|t| t.date() == date)
            .into_iter()
            .collect(),
    }
}

/// `after`'dan kesinlikle sonraki ilk oluşum. Kaçırılan oluşumlar birikmez: her zaman tek sonuç döner.
pub fn next_after(r: &Rule, after: NaiveDateTime) -> Option<NaiveDateTime> {
    if let Rule::Once { .. } = r {
        return once_at(r).filter(|t| *t > after);
    }
    let mut best: Option<NaiveDateTime> = None;
    for i in -1..=SCAN_DAYS {
        let date = after.date() + Duration::days(i);
        if best.is_some_and(|b| at(date, 0) > b) {
            break;
        }
        for c in occurrences_on(r, date) {
            if c > after && best.is_none_or(|b| c < b) {
                best = Some(c);
            }
        }
    }
    best
}

/// "Haftada N kez": bugün hatırlatılmalı mı? Hafta Pazartesi başlar.
pub fn goal_due_today(
    per_week: u8,
    done_this_week: u8,
    today: NaiveDate,
    last_done: Option<NaiveDate>,
    skipped_today: bool,
) -> bool {
    let remaining = per_week.saturating_sub(done_this_week);
    if remaining == 0 || skipped_today {
        return false;
    }
    let offset = today.weekday().num_days_from_monday();
    let days_left = 7 - offset;
    if u32::from(remaining) >= days_left {
        return true;
    }
    let week_start = today - Duration::days(i64::from(offset));
    let spacing = i64::from((7 / per_week).max(1));
    match last_done {
        Some(l) if l >= week_start => (today - l).num_days() >= spacing,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveDateTime};

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }
    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn interval_every_20_within_window() {
        let r = Rule::Interval {
            every_min: 20,
            from_min: 9 * 60,
            to_min: 22 * 60,
            days: 0x7F,
        };
        assert_eq!(
            next_after(&r, dt("2026-11-26 10:05")),
            Some(dt("2026-11-26 10:20"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-26 10:20")),
            Some(dt("2026-11-26 10:40"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-26 21:45")),
            Some(dt("2026-11-27 09:00"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-26 07:00")),
            Some(dt("2026-11-26 09:00"))
        );
    }

    #[test]
    fn interval_respects_days() {
        let r = Rule::Interval {
            every_min: 20,
            from_min: 9 * 60,
            to_min: 22 * 60,
            days: 0x1F,
        };
        assert_eq!(
            next_after(&r, dt("2026-11-27 21:59")),
            Some(dt("2026-11-30 09:00"))
        );
    }

    #[test]
    fn interval_window_across_midnight() {
        let r = Rule::Interval {
            every_min: 30,
            from_min: 20 * 60,
            to_min: 2 * 60,
            days: 0x7F,
        };
        assert_eq!(
            next_after(&r, dt("2026-11-26 23:50")),
            Some(dt("2026-11-27 00:00"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-27 01:45")),
            Some(dt("2026-11-27 20:00"))
        );
    }

    #[test]
    fn weekly_multiple_times() {
        let r = Rule::Weekly {
            days: 0b0010101,
            times: vec![20 * 60, 8 * 60],
        };
        assert_eq!(
            next_after(&r, dt("2026-11-26 12:00")),
            Some(dt("2026-11-27 08:00"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-27 08:00")),
            Some(dt("2026-11-27 20:00"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-27 20:00")),
            Some(dt("2026-11-30 08:00"))
        );
    }

    #[test]
    fn daily_at_22() {
        let r = Rule::Weekly {
            days: 0x7F,
            times: vec![22 * 60],
        };
        assert_eq!(
            next_after(&r, dt("2026-11-26 10:00")),
            Some(dt("2026-11-26 22:00"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-26 22:00")),
            Some(dt("2026-11-27 22:00"))
        );
    }

    #[test]
    fn monthly_day_clamps_to_month_end() {
        let r = Rule::MonthlyDay {
            day: 31,
            time: 9 * 60,
        };
        assert_eq!(
            next_after(&r, dt("2027-02-01 00:00")),
            Some(dt("2027-02-28 09:00"))
        );
        assert_eq!(
            next_after(&r, dt("2027-03-01 00:00")),
            Some(dt("2027-03-31 09:00"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-26 10:00")),
            Some(dt("2026-11-30 09:00"))
        );
    }

    #[test]
    fn monthly_last_day() {
        let r = Rule::MonthlyLast { time: 20 * 60 };
        assert_eq!(
            next_after(&r, dt("2026-11-26 10:00")),
            Some(dt("2026-11-30 20:00"))
        );
        assert_eq!(
            next_after(&r, dt("2026-11-30 20:00")),
            Some(dt("2026-12-31 20:00"))
        );
    }

    #[test]
    fn monthly_nth_weekday() {
        let second_tue = Rule::MonthlyNthWeekday {
            nth: 2,
            weekday: 1,
            time: 10 * 60,
        };
        assert_eq!(
            next_after(&second_tue, dt("2026-11-26 10:00")),
            Some(dt("2026-12-08 10:00"))
        );
        let last_fri = Rule::MonthlyNthWeekday {
            nth: 5,
            weekday: 4,
            time: 10 * 60,
        };
        assert_eq!(
            next_after(&last_fri, dt("2026-11-26 10:00")),
            Some(dt("2026-11-27 10:00"))
        );
        assert_eq!(
            next_after(&last_fri, dt("2026-11-27 10:00")),
            Some(dt("2026-12-25 10:00"))
        );
    }

    #[test]
    fn yearly_feb29_falls_back_to_feb28() {
        let r = Rule::Yearly {
            month: 2,
            day: 29,
            time: 10 * 60,
        };
        assert_eq!(
            next_after(&r, dt("2026-03-01 00:00")),
            Some(dt("2027-02-28 10:00"))
        );
        assert_eq!(
            next_after(&r, dt("2027-03-01 00:00")),
            Some(dt("2028-02-29 10:00"))
        );
        let valentine = Rule::Yearly {
            month: 2,
            day: 14,
            time: 10 * 60,
        };
        assert_eq!(
            next_after(&valentine, dt("2026-11-26 10:00")),
            Some(dt("2027-02-14 10:00"))
        );
    }

    #[test]
    fn next_after_skips_missed_occurrences() {
        let r = Rule::Interval {
            every_min: 20,
            from_min: 9 * 60,
            to_min: 22 * 60,
            days: 0x7F,
        };
        assert_eq!(
            next_after(&r, dt("2026-11-29 15:07")),
            Some(dt("2026-11-29 15:20"))
        );
    }

    #[test]
    fn goal_has_no_fixed_occurrence() {
        assert_eq!(
            next_after(&Rule::Goal { per_week: 3 }, dt("2026-11-26 10:00")),
            None
        );
    }

    #[test]
    fn validate_rejects_bad_rules() {
        let bad = [
            Rule::Interval {
                every_min: 0,
                from_min: 0,
                to_min: 60,
                days: 0x7F,
            },
            Rule::Interval {
                every_min: 1441,
                from_min: 0,
                to_min: 60,
                days: 0x7F,
            },
            Rule::Interval {
                every_min: 5,
                from_min: 1440,
                to_min: 60,
                days: 0x7F,
            },
            Rule::Interval {
                every_min: 5,
                from_min: 0,
                to_min: 60,
                days: 0,
            },
            Rule::Weekly {
                days: 0x7F,
                times: vec![],
            },
            Rule::Weekly {
                days: 0x7F,
                times: vec![1440],
            },
            Rule::Weekly {
                days: 0x80,
                times: vec![60],
            },
            Rule::MonthlyDay { day: 0, time: 60 },
            Rule::MonthlyDay { day: 32, time: 60 },
            Rule::MonthlyNthWeekday {
                nth: 0,
                weekday: 1,
                time: 60,
            },
            Rule::MonthlyNthWeekday {
                nth: 6,
                weekday: 1,
                time: 60,
            },
            Rule::MonthlyNthWeekday {
                nth: 1,
                weekday: 7,
                time: 60,
            },
            Rule::Yearly {
                month: 13,
                day: 1,
                time: 60,
            },
            Rule::Yearly {
                month: 2,
                day: 30,
                time: 60,
            },
            Rule::Goal { per_week: 0 },
            Rule::Goal { per_week: 8 },
        ];
        for r in bad {
            assert!(validate(&r).is_err(), "{r:?}");
        }
        assert!(
            validate(&Rule::Interval {
                every_min: 1440,
                from_min: 0,
                to_min: 0,
                days: 0x7F
            })
            .is_ok()
        );
        assert!(
            validate(&Rule::Yearly {
                month: 2,
                day: 29,
                time: 0
            })
            .is_ok()
        );
    }

    #[test]
    fn goal_spreads_over_week() {
        // 2026-11-30 Pazartesi
        assert!(goal_due_today(3, 0, d("2026-11-30"), None, false));
        assert!(!goal_due_today(
            3,
            1,
            d("2026-12-01"),
            Some(d("2026-11-30")),
            false
        ));
        assert!(goal_due_today(
            3,
            1,
            d("2026-12-02"),
            Some(d("2026-11-30")),
            false
        ));
        // Cumartesi, hiç yapılmadı: kalan 3 ≥ kalan 2 gün → yetişmek için bugün
        assert!(goal_due_today(3, 0, d("2026-12-05"), None, false));
        assert!(!goal_due_today(3, 0, d("2026-12-05"), None, true));
        assert!(!goal_due_today(
            3,
            3,
            d("2026-12-03"),
            Some(d("2026-12-02")),
            false
        ));
        // Geçen haftadan kalan "son yapılan" bu haftayı engellemez
        assert!(goal_due_today(
            1,
            0,
            d("2026-11-30"),
            Some(d("2026-11-29")),
            false
        ));
    }

    #[test]
    fn once_fires_a_single_time() {
        let r = Rule::Once {
            year: 2026,
            month: 11,
            day: 27,
            time: 21 * 60,
        };
        assert_eq!(
            next_after(&r, dt("2026-11-27 10:00")),
            Some(dt("2026-11-27 21:00"))
        );
        // Bir yıldan uzak tarihler de bulunur (gün taraması sınırına takılmaz)
        let far = Rule::Once {
            year: 2028,
            month: 3,
            day: 1,
            time: 9 * 60,
        };
        assert_eq!(
            next_after(&far, dt("2026-11-27 10:00")),
            Some(dt("2028-03-01 09:00"))
        );
        assert_eq!(next_after(&r, dt("2026-11-27 21:00")), None);
        assert_eq!(next_after(&r, dt("2026-11-28 08:00")), None);
    }

    #[test]
    fn once_validation() {
        let ok = |year, month, day, time| {
            validate(&Rule::Once {
                year,
                month,
                day,
                time,
            })
            .is_ok()
        };
        assert!(ok(2026, 11, 27, 0));
        assert!(!ok(2026, 2, 30, 600));
        assert!(!ok(2026, 13, 1, 600));
        assert!(!ok(2026, 11, 27, 1440));
        let j: Rule =
            serde_json::from_str(r#"{"type":"once","year":2026,"month":11,"day":27,"time":1260}"#)
                .unwrap();
        assert_eq!(
            j,
            Rule::Once {
                year: 2026,
                month: 11,
                day: 27,
                time: 1260
            }
        );
    }

    #[test]
    fn rule_json_shape_matches_frontend() {
        let r = Rule::Interval {
            every_min: 20,
            from_min: 540,
            to_min: 1320,
            days: 127,
        };
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"type":"interval","everyMin":20,"fromMin":540,"toMin":1320,"days":127}"#
        );
        let g: Rule = serde_json::from_str(r#"{"type":"goal","perWeek":3}"#).unwrap();
        assert_eq!(g, Rule::Goal { per_week: 3 });
    }
}
