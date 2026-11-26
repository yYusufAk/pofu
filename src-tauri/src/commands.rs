//! Arayüzün çağırdığı Tauri komutları.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use crate::db::{profile, tasks};
use crate::domain::{DayProfile, NewTask, Settings, Task, TaskPatch};
use crate::engine::chronotype::{classify, rmeq_score};
use crate::engine::daymap::{Window, WindowSpan, minutes_since_wake, spans, window_at};
use crate::engine::score::pick_task;
use crate::engine::snooze::{SnoozeChoice, offer_breakdown, snooze_until};
use crate::error::{AppError, AppResult};
use crate::runtime::{
    AppState, PopupPayload, candidates, close_popup, current_popup, day_start_unix, emit_tasks_changed, local_to_unix, lock, now_local,
    now_unix, show_task,
};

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

fn require_profile(conn: &rusqlite::Connection) -> AppResult<DayProfile> {
    profile::get_profile(conn)?.ok_or_else(|| AppError::NotFound("profile".into()))
}

#[tauri::command]
pub fn tasks_list(state: State<'_, AppState>) -> AppResult<Vec<Task>> {
    let db = lock(&state.db);
    let p = profile::get_profile(&db)?;
    tasks::list_visible(&db, day_start_unix(p.as_ref()))
}

#[tauri::command]
pub fn task_create(app: AppHandle, state: State<'_, AppState>, input: NewTask) -> AppResult<Task> {
    let t = tasks::create(&lock(&state.db), input, now_unix())?;
    emit_tasks_changed(&app);
    Ok(t)
}

#[tauri::command]
pub fn task_update(app: AppHandle, state: State<'_, AppState>, id: String, patch: TaskPatch) -> AppResult<Task> {
    let t = tasks::update(&lock(&state.db), &id, patch, now_unix())?;
    emit_tasks_changed(&app);
    Ok(t)
}

#[tauri::command]
pub fn task_complete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<Task> {
    let t = tasks::complete(&lock(&state.db), &id, now_unix())?;
    emit_tasks_changed(&app);
    Ok(t)
}

#[tauri::command]
pub fn task_reopen(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<Task> {
    let t = tasks::reopen(&lock(&state.db), &id, now_unix())?;
    emit_tasks_changed(&app);
    Ok(t)
}

#[tauri::command]
pub fn task_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    tasks::soft_delete(&lock(&state.db), &id, now_unix())?;
    emit_tasks_changed(&app);
    Ok(())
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
    let p = DayProfile { wake_min: input.wake_min, sleep_min: input.sleep_min, rmeq_score: score, chronotype: classify(score) };
    profile::save_profile(&lock(&state.db), &p, now_unix())?;
    Ok(p)
}

#[tauri::command]
pub fn daymap_today(state: State<'_, AppState>) -> AppResult<DayMapDto> {
    let p = require_profile(&lock(&state.db))?;
    let t = now_local().time();
    Ok(DayMapDto { wake_min: p.wake_min, spans: spans(&p), current: window_at(&p, t), minutes_since_wake: minutes_since_wake(&p, t) })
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
    app.autolaunch().enable().map_err(|e| AppError::Other(e.to_string()))
}

#[tauri::command]
pub fn autostart_is_enabled(app: AppHandle) -> AppResult<bool> {
    app.autolaunch().is_enabled().map_err(|e| AppError::Other(e.to_string()))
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
                let choice = if action == PopupActionKind::NotToday { SnoozeChoice::NotToday } else { snooze.unwrap_or(SnoozeChoice::Min10) };
                let until = local_to_unix(snooze_until(choice, now_local(), &p));
                tasks::snooze(&db, &task_id, until, now)?;
                offer = action == PopupActionKind::Snooze && offer_breakdown(task.snooze_count, task.first_step.is_some());
            }
            PopupActionKind::Delete => tasks::soft_delete(&db, &task_id, now)?,
        }
        if let Some(n) = lock(&state.current_nudge).clone() {
            profile::log_nudge_action(&db, &n, action.as_str(), now)?;
        }
    }
    emit_tasks_changed(&app);
    Ok(PopupOutcome { offer_breakdown: offer })
}

#[tauri::command]
pub fn popup_save_first_step(app: AppHandle, state: State<'_, AppState>, task_id: String, step: String) -> AppResult<()> {
    tasks::set_first_step(&lock(&state.db), &task_id, &step, now_unix())?;
    emit_tasks_changed(&app);
    Ok(())
}

/// Pencere yok etme/oluşturma ana iş parçacığını bekler; Windows'ta senkron komutlarda kilitlenmemek için async.
#[tauri::command]
pub async fn popup_close(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    lock(&state.core).on_closed(now_unix());
    *lock(&state.current_nudge) = None;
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
        pick_task(&cands, window, now_unix(), settings.intensity).or_else(|| cands.first().map(|c| c.task.id.clone()))
    };
    let Some(id) = id else { return Err(AppError::NotFound("open task".into())) };
    lock(&state.core).force(id.clone(), now_unix());
    show_task(&app, &id)
}
