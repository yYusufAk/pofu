//! Sabah planı, akşam kapanışı ve günün en önemli işleri.

use serde::Deserialize;
use tauri::{AppHandle, State};

use super::require_profile;
use crate::db::{profile, tasks};
use crate::domain::{Task, TaskPatch};
use crate::error::AppResult;
use crate::runtime::{AppState, day_key, emit_tasks_changed, lock, next_day_key, now_unix};

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RitualAnswer {
    Later,
    Skip,
}

fn log(state: &AppState, db: &rusqlite::Connection, action: &str) -> AppResult<()> {
    if let Some(n) = lock(&state.current_nudge).clone() {
        profile::log_nudge_action(db, &n, action, now_unix())?;
    }
    Ok(())
}

/// Bugünün en önemli işleri (sırayla, en fazla 3).
#[tauri::command]
pub fn ritual_morning_save(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    {
        let db = lock(&state.db);
        let p = profile::get_profile(&db)?;
        tasks::set_picks(&db, &day_key(p.as_ref()), &ids, now_unix())?;
        log(&state, &db, "done")?;
    }
    emit_tasks_changed(&app);
    Ok(())
}

/// Yarının ilk işi: görev + (yazıldıysa) ilk adım ve "ne zaman, nerede".
#[tauri::command]
pub fn ritual_evening_save(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: Option<String>,
    first_step: Option<String>,
    when_where: Option<String>,
) -> AppResult<()> {
    {
        let db = lock(&state.db);
        let now = now_unix();
        if let Some(id) = task_id {
            let p = require_profile(&db)?;
            let filled = |v: Option<String>| v.filter(|s| !s.trim().is_empty()).map(Some);
            tasks::update(
                &db,
                &id,
                TaskPatch {
                    first_step: filled(first_step),
                    when_where: filled(when_where),
                    ..TaskPatch::default()
                },
                now,
            )?;
            tasks::set_picks(&db, &next_day_key(&p), &[id], now)?;
        }
        log(&state, &db, "done")?;
    }
    emit_tasks_changed(&app);
    Ok(())
}

/// Sabah/akşam sorusunu ertele ya da bugünlük geç.
#[tauri::command]
pub fn ritual_answer(state: State<'_, AppState>, answer: RitualAnswer) -> AppResult<()> {
    let db = lock(&state.db);
    log(
        &state,
        &db,
        match answer {
            RitualAnswer::Later => "later",
            RitualAnswer::Skip => "skip",
        },
    )
}

/// Görevi bugünün en önemli işlerine ekler/çıkarır.
#[tauri::command]
pub fn task_pick(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    on: bool,
) -> AppResult<Task> {
    let t = {
        let db = lock(&state.db);
        let p = profile::get_profile(&db)?;
        tasks::set_pick(&db, &id, &day_key(p.as_ref()), on, now_unix())?
    };
    emit_tasks_changed(&app);
    Ok(t)
}
