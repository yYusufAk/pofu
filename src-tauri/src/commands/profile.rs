use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;

use super::require_profile;
use crate::clock::SystemClock;
use crate::db::{learn, profile};
use crate::domain::{DayProfile, Settings};
use crate::engine::chronotype::{classify, rmeq_score};
use crate::engine::daymap::{
    Window, WindowSpan, minutes_since_wake, spans, validate_times, window_at,
};
use crate::error::{AppError, AppResult};
use crate::runtime::{AppState, EV_SETTINGS_CHANGED, lock, now_local, now_unix, sandbox};

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub wake_min: u16,
    pub sleep_min: u16,
    pub rmeq_answers: [u8; 5],
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DayMapDto {
    pub wake_min: u16,
    pub spans: Vec<WindowSpan>,
    pub current: Window,
    pub minutes_since_wake: u16,
}

#[tauri::command]
pub fn profile_get(state: State<'_, AppState>) -> AppResult<Option<DayProfile>> {
    profile::get_profile(&lock(&state.db))
}

#[tauri::command]
pub fn profile_save(state: State<'_, AppState>, input: ProfileInput) -> AppResult<DayProfile> {
    validate_times(input.wake_min, input.sleep_min)?;
    let score = rmeq_score(input.rmeq_answers)?;
    let p = DayProfile {
        wake_min: input.wake_min,
        sleep_min: input.sleep_min,
        rmeq_score: score,
        chronotype: classify(score),
        learned_shift_min: 0,
    };
    let db = lock(&state.db);
    profile::save_profile(&db, &p, now_unix())?;
    // Öğrenilmiş kayma korunur: kayıttaki güncel hâli döndür.
    require_profile(&db)
}

#[tauri::command]
pub fn daymap_today(state: State<'_, AppState>) -> AppResult<DayMapDto> {
    let p = require_profile(&lock(&state.db))?;
    let t = now_local().time();
    Ok(DayMapDto {
        wake_min: p.wake_min,
        spans: spans(&p),
        current: window_at(&p, t),
        minutes_since_wake: minutes_since_wake(&p, t),
    })
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> AppResult<Settings> {
    profile::get_settings(&lock(&state.db))
}

#[tauri::command]
pub fn settings_save(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> AppResult<()> {
    let shifted = {
        let db = lock(&state.db);
        let before = profile::get_settings(&db)?.learn_hours;
        profile::save_settings_from_ui(&db, &settings)?;
        // "Saatlerimi öğren" açılıp kapanınca gün haritası hemen güncellensin.
        match profile::get_profile(&db)? {
            Some(p) if before != settings.learn_hours => {
                learn::refresh_shift(&db, &SystemClock, &p, settings.learn_hours, now_unix())?
            }
            _ => false,
        }
    };
    if shifted {
        let _ = app.emit(EV_SETTINGS_CHANGED, ());
    }
    Ok(())
}

/// Öğrenilen saatleri siler; gün haritası başlangıç hâline döner.
#[tauri::command]
pub fn learn_reset(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    learn::reset(&lock(&state.db), now_unix())?;
    let _ = app.emit(EV_SETTINGS_CHANGED, ());
    Ok(())
}

/// "Yazarak cevapla" tercihi (pop-up'tan): diğer ayarların güncel hâlini ezmez.
#[tauri::command]
pub fn settings_set_typed(app: AppHandle, state: State<'_, AppState>, on: bool) -> AppResult<()> {
    {
        let db = lock(&state.db);
        let mut s = profile::get_settings(&db)?;
        s.typed_answers = on;
        profile::save_settings(&db, &s)?;
    }
    let _ = app.emit(EV_SETTINGS_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub fn autostart_enable(app: AppHandle) -> AppResult<()> {
    if sandbox::active() {
        return Ok(());
    }
    app.autolaunch()
        .enable()
        .map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
pub fn autostart_is_enabled(app: AppHandle) -> AppResult<bool> {
    if sandbox::active() {
        return Ok(false);
    }
    app.autolaunch()
        .is_enabled()
        .map_err(|e| AppError::Other(e.to_string()))
}

/// Sadece kalkış/yatış saatlerini değiştirir; kronotip skoru korunur.
#[tauri::command]
pub fn profile_set_times(
    state: State<'_, AppState>,
    wake_min: u16,
    sleep_min: u16,
) -> AppResult<DayProfile> {
    validate_times(wake_min, sleep_min)?;
    let db = lock(&state.db);
    let mut p = require_profile(&db)?;
    p.wake_min = wake_min;
    p.sleep_min = sleep_min;
    profile::save_profile(&db, &p, now_unix())?;
    Ok(p)
}

#[tauri::command]
pub fn autostart_disable(app: AppHandle) -> AppResult<()> {
    if sandbox::active() {
        return Ok(());
    }
    app.autolaunch()
        .disable()
        .map_err(|e| AppError::Other(e.to_string()))
}
