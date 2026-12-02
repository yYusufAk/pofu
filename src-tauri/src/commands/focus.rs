//! Odak sayacı komutları (hap penceresi, Bugün ekranı ve "Nasıl gitti?" pop-up'ı).

use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::db::{focus as store, profile};
use crate::engine::focus::FocusSession;
use crate::error::{AppError, AppResult};
use crate::runtime::{AppState, focus, lock, now_unix};

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FocusAnswer {
    Done,
    Continue,
    Break,
    Stop,
    /// İş bitti, görevsiz serbest çalışmaya devam.
    DoneFree,
}

impl FocusAnswer {
    fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Continue => "continue",
            Self::Break => "break",
            Self::Stop => "stopped",
            Self::DoneFree => "done",
        }
    }
}

#[tauri::command]
pub fn focus_current(state: State<'_, AppState>) -> AppResult<Option<FocusSession>> {
    store::active(&lock(&state.db))
}

/// Hap penceresi oluşturduğu için async.
#[tauri::command]
pub async fn focus_start(
    app: AppHandle,
    task_id: Option<String>,
    minutes: Option<u16>,
) -> AppResult<FocusSession> {
    focus::start(&app, task_id.as_deref(), minutes)
}

#[tauri::command]
pub fn focus_toggle_pause(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<FocusSession>> {
    let s = store::toggle_pause(&lock(&state.db), now_unix())?;
    focus::emit_changed(&app);
    Ok(s)
}

/// Haptan bitirme: `done` ise görev de tamamlanır.
#[tauri::command]
pub async fn focus_end(app: AppHandle, done: bool) -> AppResult<()> {
    focus::finish(&app, if done { "done" } else { "stopped" })?;
    Ok(())
}

/// "Nasıl gitti?" cevabı.
#[tauri::command]
pub async fn focus_checkin(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    answer: FocusAnswer,
) -> AppResult<()> {
    let current = {
        let db = lock(&state.db);
        let current = store::active(&db)?
            .filter(|s| s.id == session_id)
            .ok_or_else(|| AppError::NotFound(session_id))?;
        if let Some(n) = lock(&state.current_nudge).clone() {
            profile::log_nudge_action(&db, &n, answer.as_str(), now_unix())?;
        }
        current
    };
    match answer {
        FocusAnswer::Done | FocusAnswer::Stop => {
            focus::finish(&app, answer.as_str())?;
        }
        FocusAnswer::DoneFree => {
            focus::finish(&app, "done")?;
            focus::start(&app, None, Some(0))?;
        }
        FocusAnswer::Continue => {
            store::end_active(&lock(&state.db), "continue", now_unix())?;
            // Görev bu arada silinmişse görevsiz devam eder.
            if focus::start(&app, current.task_id.as_deref(), None).is_err() {
                focus::start(&app, None, None)?;
            }
        }
        FocusAnswer::Break => {
            store::end_active(&lock(&state.db), "break", now_unix())?;
            focus::start_break(&app, &current)?;
        }
    }
    Ok(())
}
