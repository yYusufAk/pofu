use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::require_profile;
use crate::db::{profile, tasks};
use crate::engine::daymap::{Window, window_at};
use crate::engine::scheduler::Item;
use crate::engine::score::pick_task;
use crate::engine::snooze::{SnoozeChoice, offer_breakdown, snooze_until};
use crate::error::{AppError, AppResult};
use crate::runtime::{
    AppState, PopupPayload, candidates, close_popup, current_popup, emit_tasks_changed,
    local_to_unix, lock, now_local, now_unix, show_task,
};

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PopupActionKind {
    Done,
    Started,
    Snooze,
    NotToday,
    Delete,
}

impl PopupActionKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Started => "started",
            Self::Snooze => "snooze",
            Self::NotToday => "not_today",
            Self::Delete => "delete",
        }
    }
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PopupOutcome {
    pub offer_breakdown: bool,
}

#[tauri::command]
pub fn popup_action(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    action: PopupActionKind,
    snooze: Option<SnoozeChoice>,
) -> AppResult<PopupOutcome> {
    let now = now_unix();
    let mut offer = false;
    {
        let db = lock(&state.db);
        let task = tasks::get(&db, &task_id)?;
        match action {
            PopupActionKind::Done => {
                tasks::complete(&db, &task_id, now)?;
            }
            PopupActionKind::Started => {
                tasks::mark_started(&db, &task_id, now)?;
            }
            PopupActionKind::Snooze | PopupActionKind::NotToday => {
                let p = require_profile(&db)?;
                let choice = if action == PopupActionKind::NotToday {
                    SnoozeChoice::NotToday
                } else {
                    snooze.unwrap_or(SnoozeChoice::Min10)
                };
                let until = local_to_unix(snooze_until(choice, now_local(), &p));
                tasks::snooze(&db, &task_id, until, now)?;
                offer = action == PopupActionKind::Snooze
                    && offer_breakdown(task.snooze_count, task.first_step.is_some());
            }
            PopupActionKind::Delete => tasks::soft_delete(&db, &task_id, now)?,
        }
        if let Some(n) = lock(&state.current_nudge).clone() {
            profile::log_nudge_action(&db, &n, action.as_str(), now)?;
        }
    }
    emit_tasks_changed(&app);
    Ok(PopupOutcome {
        offer_breakdown: offer,
    })
}

#[tauri::command]
pub fn popup_save_first_step(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    step: String,
) -> AppResult<()> {
    tasks::set_first_step(&lock(&state.db), &task_id, &step, now_unix())?;
    emit_tasks_changed(&app);
    Ok(())
}

/// Pencere yok etme/oluşturma ana iş parçacığını bekler; Windows'ta senkron komutlarda kilitlenmemek için async.
#[tauri::command]
pub async fn popup_close(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    lock(&state.core).on_closed(now_unix());
    *lock(&state.current_nudge) = None;
    *lock(&state.review_deck) = None;
    close_popup(&app);
    Ok(())
}

#[tauri::command]
pub fn popup_current(app: AppHandle) -> AppResult<Option<PopupPayload>> {
    current_popup(&app)
}

/// Sadece geliştirme sürümünde: kuralları atlayıp en uygun görevi hemen göster.
#[tauri::command]
pub async fn dev_trigger_now(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    if !cfg!(debug_assertions) {
        return Err(AppError::Other("dev only".into()));
    }
    let id = {
        let db = lock(&state.db);
        let p = require_profile(&db)?;
        let settings = profile::get_settings(&db)?;
        let cands = candidates(&db, Some(&p))?;
        let window = match window_at(&p, now_local().time()) {
            Window::Quiet => Window::Neutral,
            w => w,
        };
        pick_task(&cands, window, now_unix(), settings.intensity)
            .or_else(|| cands.first().map(|c| c.task.id.clone()))
    };
    let Some(id) = id else {
        return Err(AppError::NotFound("open task".into()));
    };
    lock(&state.core).force(Item::Task(id.clone()), now_unix());
    show_task(&app, &id)
}
