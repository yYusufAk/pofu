//! Yerel saat ↔ unix çevirisi. Depolar bu arayüzü alır; böylece testler sistem saat dilimine bağlı kalmaz.

use chrono::{DateTime, Local, NaiveDateTime, TimeZone};

pub trait LocalClock {
    fn to_unix(&self, t: NaiveDateTime) -> i64;
    fn to_local(&self, unix: i64) -> NaiveDateTime;
}

/// Sistemin yerel saat dilimi.
pub struct SystemClock;

impl LocalClock for SystemClock {
    fn to_unix(&self, t: NaiveDateTime) -> i64 {
        Local
            .from_local_datetime(&t)
            .earliest()
            .map_or_else(|| t.and_utc().timestamp(), |d| d.timestamp())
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
