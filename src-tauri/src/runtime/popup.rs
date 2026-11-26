//! Pop-up içeriği: gösterilecek öğeyi hazırlar, nudge kaydı açar ve pop-up penceresine gönderir.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::windows::show_popup_no_activate;
use super::{AppState, EV_POPUP_SHOW, lock, now_unix};
use crate::db::{profile, tasks};
use crate::domain::Task;
use crate::engine::scheduler::Item;
use crate::error::{AppError, AppResult};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PopupPayload {
    pub nudge_id: String,
    pub task: Task,
}

/// Görevi pop-up'ta gösterir ve nudge kaydı açar.
pub fn show_task(app: &AppHandle, task_id: &str) -> AppResult<()> {
    let state = app.state::<AppState>();
    let payload = {
        let db = lock(&state.db);
        let task = tasks::get(&db, task_id)?;
        let nudge_id = profile::log_nudge_shown(&db, "task", task_id, now_unix())?;
        PopupPayload { nudge_id, task }
    };
    *lock(&state.current_nudge) = Some(payload.nudge_id.clone());
    if !show_popup_no_activate(app) {
        return Err(AppError::Other("popup window could not be created".into()));
    }
    app.emit_to("popup", EV_POPUP_SHOW, payload).map_err(|e| AppError::Other(e.to_string()))?;
    Ok(())
}

/// Şu an gösterilen pop-up (pop-up sayfası geç yüklenirse içeriği buradan alır).
pub fn current_popup(app: &AppHandle) -> AppResult<Option<PopupPayload>> {
    let state = app.state::<AppState>();
    let Some(Item::Task(task_id)) = lock(&state.core).showing_item().cloned() else { return Ok(None) };
    let Some(nudge_id) = lock(&state.current_nudge).clone() else { return Ok(None) };
    let task = tasks::get(&lock(&state.db), &task_id)?;
    Ok(Some(PopupPayload { nudge_id, task }))
}

