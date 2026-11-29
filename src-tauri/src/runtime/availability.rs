//! Müsaitlik: elle susturma ("2 saat müsait değilim") ve haftalık dolu saatlerin şu anki etkisi.

use chrono::{Duration, NaiveTime};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::{
    AppState, EV_SETTINGS_CHANGED, bedtime_unix, local_to_unix, lock, now_local, now_unix,
};
use crate::db::profile;
use crate::domain::Settings;
use crate::engine::busy::{MuteSource, busy_until, muted_until};
use crate::error::{AppError, AppResult};

/// Uyku profili yoksa "bugün boyunca" bu kadar sürer.
const TODAY_FALLBACK_SECS: i64 = 6 * 3600;
const MAX_MINUTES: i64 = 7 * 24 * 60;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Availability {
    /// Bu ana kadar hatırlatma gelmez (None = müsait).
    pub until: Option<i64>,
    pub source: Option<MuteSource>,
}

/// Ne kadar müsait değil.
#[derive(Clone, Copy, Debug)]
pub enum MuteFor {
    Minutes(i64),
    /// Saate kadar (gün içi dakika; geçmişse yarın).
    Until(u16),
    /// Yatana kadar.
    Today,
}

fn schedule_end(s: &Settings) -> Option<i64> {
    busy_until(&s.busy, now_local()).map(local_to_unix)
}

pub fn current(s: &Settings) -> Availability {
    let m = muted_until(s.quiet_until, schedule_end(s), s.busy_off_until, now_unix());
    Availability {
        until: m.map(|m| m.0),
        source: m.map(|m| m.1),
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit(EV_SETTINGS_CHANGED, ());
}

/// Elle susturur; bitiş anını döndürür.
pub fn mute(app: &AppHandle, how: MuteFor) -> AppResult<i64> {
    let now = now_unix();
    let until = match how {
        MuteFor::Minutes(m) if (1..=MAX_MINUTES).contains(&m) => now + m * 60,
        MuteFor::Minutes(_) => return Err(AppError::Validation("minutes".into())),
        MuteFor::Until(min) if min < 1440 => {
            let l = now_local();
            let mut t = l.date().and_time(NaiveTime::MIN) + Duration::minutes(i64::from(min));
            if t <= l {
                t += Duration::days(1);
            }
            local_to_unix(t)
        }
        MuteFor::Until(_) => return Err(AppError::Validation("until".into())),
        MuteFor::Today => {
            let state = app.state::<AppState>();
            let p = profile::get_profile(&lock(&state.db))?;
            p.map(|p| bedtime_unix(&p))
                .filter(|b| *b > now)
                .unwrap_or(now + TODAY_FALLBACK_SECS)
        }
    };
    {
        let state = app.state::<AppState>();
        let db = lock(&state.db);
        let mut s = profile::get_settings(&db)?;
        s.quiet_until = Some(until);
        profile::save_settings(&db, &s)?;
    }
    changed(app);
    Ok(until)
}

/// "Müsaitim": elle susturma kalkar; dolu saatin içindeysek o aralık bitene kadar yok sayılır.
pub fn unmute(app: &AppHandle) -> AppResult<()> {
    {
        let state = app.state::<AppState>();
        let db = lock(&state.db);
        let mut s = profile::get_settings(&db)?;
        s.quiet_until = None;
        s.busy_off_until = schedule_end(&s);
        profile::save_settings(&db, &s)?;
    }
    changed(app);
    Ok(())
}
