//! Yedek alma, listeleme ve geri yükleme.

use std::path::PathBuf;

use tauri::{AppHandle, Emitter, State};

use crate::clock::SystemClock;
use crate::db::backup::{self, BackupInfo, BackupKind};
use crate::error::{AppError, AppResult};
use crate::runtime::{AppState, after_restore, lock, now_local, now_unix};

pub const EV_BACKUPS_CHANGED: &str = "backups:changed";

pub fn backup_dir(state: &AppState) -> PathBuf {
    state.data_dir.join(backup::DIR)
}

#[tauri::command]
pub fn backups_list(state: State<'_, AppState>) -> Vec<BackupInfo> {
    backup::list(&backup_dir(&state), &SystemClock)
}

#[tauri::command]
pub async fn backup_now(app: AppHandle, state: State<'_, AppState>) -> AppResult<Vec<BackupInfo>> {
    let dir = backup_dir(&state);
    backup::create(&lock(&state.db), &dir, BackupKind::Manual, now_local())?;
    let _ = app.emit(EV_BACKUPS_CHANGED, ());
    Ok(backup::list(&dir, &SystemClock))
}

/// Pop-up/hap pencerelerini kapatıp durumu sıfırladığı için async.
#[tauri::command]
pub async fn backup_restore(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> AppResult<()> {
    backup::restore_file(
        &lock(&state.db),
        &backup_dir(&state),
        &name,
        &SystemClock,
        now_unix(),
    )?;
    after_restore(&app);
    Ok(())
}

#[tauri::command]
pub async fn backup_restore_json(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> AppResult<()> {
    backup::restore_json(
        &lock(&state.db),
        &backup_dir(&state),
        &text,
        &SystemClock,
        now_unix(),
    )?;
    after_restore(&app);
    Ok(())
}

/// Tam yedek (JSON metni).
#[tauri::command]
pub fn backup_json(state: State<'_, AppState>) -> AppResult<String> {
    backup::export_json(&lock(&state.db), now_unix())
}

/// Yedek klasörünü Dosya Gezgini'nde açar.
#[tauri::command]
pub fn backup_open_folder(state: State<'_, AppState>) -> AppResult<()> {
    let dir = backup_dir(&state);
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Other(e.to_string()))?;
    std::process::Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| AppError::Other(e.to_string()))
}
