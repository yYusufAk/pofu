//! Yerel saat ↔ unix çevirisi. Depolar bu arayüzü alır; böylece testler sistem saat dilimine bağlı kalmaz.

use chrono::{DateTime, Duration, Local, NaiveDateTime, TimeZone};

/// Yerel zamanı unix'e çevirir. Yaz saati boşluğundaki (var olmayan) bir saat bir saat ileri kaydırılır.
pub fn local_to_unix_in<Tz: TimeZone>(tz: &Tz, t: NaiveDateTime) -> i64 {
    tz.from_local_datetime(&t)
        .earliest()
        .or_else(|| tz.from_local_datetime(&(t + Duration::hours(1))).earliest())
        .map_or_else(|| t.and_utc().timestamp(), |d| d.timestamp())
}

pub trait LocalClock {
    fn to_unix(&self, t: NaiveDateTime) -> i64;
    fn to_local(&self, unix: i64) -> NaiveDateTime;
}

/// Sistemin yerel saat dilimi.
pub struct SystemClock;

impl LocalClock for SystemClock {
    fn to_unix(&self, t: NaiveDateTime) -> i64 {
        local_to_unix_in(&Local, t)
    }
    fn to_local(&self, unix: i64) -> NaiveDateTime {
        Local.timestamp_opt(unix, 0).single().map_or_else(
            || {
                DateTime::from_timestamp(unix, 0)
                    .unwrap_or_default()
                    .naive_utc()
            },
            |d| d.naive_local(),
        )
    }
}

/// Testler için: yerel saat = UTC.
pub struct UtcClock;

impl LocalClock for UtcClock {
    fn to_unix(&self, t: NaiveDateTime) -> i64 {
        t.and_utc().timestamp()
    }
    fn to_local(&self, unix: i64) -> NaiveDateTime {
        DateTime::from_timestamp(unix, 0)
            .unwrap_or_default()
            .naive_utc()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDateTime;

    #[test]
    fn dst_gap_moves_forward_one_hour() {
        let ny = chrono_tz::America::New_York;
        let gap = NaiveDateTime::parse_from_str("2027-03-14 02:30", "%Y-%m-%d %H:%M").unwrap();
        let ok = NaiveDateTime::parse_from_str("2027-03-14 03:30", "%Y-%m-%d %H:%M").unwrap();
        assert_eq!(local_to_unix_in(&ny, gap), local_to_unix_in(&ny, ok));
        let normal = NaiveDateTime::parse_from_str("2027-03-13 02:30", "%Y-%m-%d %H:%M").unwrap();
        assert_eq!(
            local_to_unix_in(&ny, normal),
            normal.and_utc().timestamp() + 5 * 3600
        );
    }
}
