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
    AppState, PopupPayload, candidates, clear_popup_state, close_popup, current_popup,
    emit_tasks_changed, focus, local_to_unix, lock, now_local, now_unix, show_item, show_task,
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
    focus_minutes: Option<u16>,
) -> AppResult<PopupOutcome> {
    let now = now_unix();
    let mut offer = false;
    let mut start_focus = false;
    {
        let db = lock(&state.db);
        let task = tasks::get(&db, &task_id)?;
        match action {
            PopupActionKind::Done => {
                tasks::complete(&db, &task_id, now)?;
            }
            PopupActionKind::Started => {
                tasks::mark_started(&db, &task_id, now)?;
                start_focus = focus_minutes.is_some() || profile::get_settings(&db)?.focus_on_start;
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
    if matches!(action, PopupActionKind::Done | PopupActionKind::Delete) {
        focus::task_gone(&app, &task_id);
    }
    emit_tasks_changed(&app);
    if start_focus {
        focus::start_later(&app, Some(task_id), focus_minutes);
    }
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
    clear_popup_state(&state);
    close_popup(&app);
    Ok(())
}

#[tauri::command]
pub fn popup_current(app: AppHandle) -> Option<PopupPayload> {
    current_popup(&app)
}

/// Hoş geldin özetinden tekrar oturumuna geçer (aynı pencerede).
#[tauri::command]
pub async fn popup_start_review(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    {
        // Tek kilitte: zamanlayıcı arada başka bir şey göstermesin.
        let mut core = lock(&state.core);
        core.on_closed(now_unix());
        core.force(Item::Review, now_unix());
    }
    *lock(&state.review_deck) = None;
    *lock(&state.review_practice) = false;
    if let Err(e) = show_item(&app, &Item::Review) {
        clear_popup_state(&state);
        close_popup(&app);
        return Err(e);
    }
    Ok(())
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
        let cands = candidates(&db, Some(&p), None)?;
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
