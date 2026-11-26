use tauri::State;

use crate::clock::SystemClock;
use crate::db::progress::{ProgressSummary, summarize};
use crate::error::AppResult;
use crate::runtime::{AppState, lock, now_unix};

use super::require_profile;

#[tauri::command]
pub fn progress_summary(state: State<'_, AppState>) -> AppResult<ProgressSummary> {
    let db = lock(&state.db);
    let prof = require_profile(&db)?;
    summarize(&db, &SystemClock, &prof, now_unix())
}
