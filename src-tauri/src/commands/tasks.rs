use tauri::{AppHandle, State};

use crate::db::{profile, tasks};
use crate::domain::{NewTask, Task, TaskPatch};
use crate::error::AppResult;
use crate::runtime::{AppState, day_start_unix, emit_tasks_changed, focus, lock, now_unix};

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
