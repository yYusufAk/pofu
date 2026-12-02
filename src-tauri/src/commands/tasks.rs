use tauri::{AppHandle, State};

use crate::db::{focus as focus_store, profile, tasks};
use crate::domain::{NewTask, Task, TaskPatch};
use crate::error::AppResult;
use crate::runtime::{AppState, emit_tasks_changed, focus, lock, now_unix, week_start_unix};

#[tauri::command]
pub fn tasks_list(state: State<'_, AppState>) -> AppResult<Vec<Task>> {
    let db = lock(&state.db);
    let p = profile::get_profile(&db)?;
    // Bu hafta bitenler de listede durur ("Tamamlananlar"); daha eskiler arşivde.
    with_minutes(&db, tasks::list_visible(&db, week_start_unix(p.as_ref()))?)
}

fn with_minutes(db: &rusqlite::Connection, mut v: Vec<Task>) -> AppResult<Vec<Task>> {
    let m = focus_store::minutes_by_task(db, now_unix())?;
    for t in &mut v {
        t.worked_min = m.get(&t.id).copied().unwrap_or(0);
    }
    Ok(v)
}

/// Eski tamamlananlar: `before`'dan önce bitenler, sayfa sayfa.
#[tauri::command]
pub fn tasks_archive(state: State<'_, AppState>, before: i64, limit: u32) -> AppResult<Vec<Task>> {
    let db = lock(&state.db);
    with_minutes(&db, tasks::done_before(&db, before, limit.min(200))?)
}

/// Bu işin toplam süresini ayarlar (biten ya da süren iş); mevcut sürenin üstüne eklemez.
#[tauri::command]
pub fn task_set_time(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    minutes: u32,
) -> AppResult<()> {
    if minutes > 24 * 60 {
        return Err(crate::error::AppError::Validation("minutes".into()));
    }
    {
        let db = lock(&state.db);
        let t = tasks::get(&db, &id)?;
        focus_store::set_task_total(
            &db,
            &id,
            &t.title,
            minutes,
            t.completed_at.unwrap_or_else(now_unix),
            now_unix(),
        )?;
    }
    emit_tasks_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn task_create(app: AppHandle, state: State<'_, AppState>, input: NewTask) -> AppResult<Task> {
    let t = tasks::create(&lock(&state.db), input, now_unix())?;
    emit_tasks_changed(&app);
    Ok(t)
}

#[tauri::command]
pub fn task_update(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    patch: TaskPatch,
) -> AppResult<Task> {
    let t = tasks::update(&lock(&state.db), &id, patch, now_unix())?;
    emit_tasks_changed(&app);
    Ok(t)
}

#[tauri::command]
pub fn task_complete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<Task> {
    let t = tasks::complete(&lock(&state.db), &id, now_unix())?;
    focus::task_gone(&app, &id);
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
    focus::task_gone(&app, &id);
    emit_tasks_changed(&app);
    Ok(())
}
