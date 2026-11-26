use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use super::require_profile;
use crate::db::profile;
use crate::domain::{DayProfile, Settings};
use crate::engine::chronotype::{classify, rmeq_score};
use crate::engine::daymap::{Window, WindowSpan, minutes_since_wake, spans, window_at};
use crate::error::{AppError, AppResult};
use crate::runtime::{AppState, lock, now_local, now_unix};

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
    if input.wake_min >= 1440 || input.sleep_min >= 1440 || input.wake_min == input.sleep_min {
        return Err(AppError::Validation("wake/sleep".into()));
    }
    let score = rmeq_score(input.rmeq_answers)?;
    let p = DayProfile {
        wake_min: input.wake_min,
        sleep_min: input.sleep_min,
        rmeq_score: score,
        chronotype: classify(score),
    };
    profile::save_profile(&lock(&state.db), &p, now_unix())?;
    Ok(p)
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
pub fn settings_save(state: State<'_, AppState>, settings: Settings) -> AppResult<()> {
    profile::save_settings(&lock(&state.db), &settings)
}

#[tauri::command]
pub fn autostart_enable(app: AppHandle) -> AppResult<()> {
    app.autolaunch()
        .enable()
        .map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
pub fn autostart_is_enabled(app: AppHandle) -> AppResult<bool> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| AppError::Other(e.to_string()))
}
