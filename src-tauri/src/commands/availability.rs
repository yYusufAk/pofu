//! "Müsait değilim" komutları.

use tauri::{AppHandle, State};

use crate::db::{profile, reminders};
use crate::engine::scheduler::Item;
use crate::error::AppResult;
use crate::runtime::availability::{self, Availability, MuteFor};
use crate::runtime::{AppState, emit_reminders_changed, lock, now_unix};

/// Dakika verilirse o kadar, saat verilirse o saate kadar, ikisi de yoksa bugün boyunca (yatana kadar).
fn how(minutes: Option<i64>, until: Option<u16>) -> MuteFor {
    match (minutes, until) {
        (Some(m), _) => MuteFor::Minutes(m),
        (None, Some(t)) => MuteFor::Until(t),
        (None, None) => MuteFor::Today,
    }
}

#[tauri::command]
pub fn availability_get(state: State<'_, AppState>) -> AppResult<Availability> {
    Ok(availability::current(&profile::get_settings(&lock(
        &state.db,
    ))?))
}

#[tauri::command]
pub fn mute_set(app: AppHandle, minutes: Option<i64>, until: Option<u16>) -> AppResult<i64> {
    availability::mute(&app, how(minutes, until))
}

#[tauri::command]
pub fn mute_clear(app: AppHandle) -> AppResult<()> {
    availability::unmute(&app)
}

/// Pop-up'tan "müsait değilim": susturur; açık hatırlatıcı susturma bitince yeniden gelir. Görev erteleme sayılmaz.
#[tauri::command]
pub fn popup_busy(
    app: AppHandle,
    state: State<'_, AppState>,
    minutes: Option<i64>,
) -> AppResult<()> {
    let until = availability::mute(&app, how(minutes, None))?;
    let item = lock(&state.core).showing_item().cloned();
    {
        let db = lock(&state.db);
        let now = now_unix();
        if let Some(Item::Reminder(id)) = &item {
            reminders::snooze(&db, id, until, now)?;
        }
        if let Some(n) = lock(&state.current_nudge).clone() {
            profile::log_nudge_action(&db, &n, "busy", now)?;
        }
    }
    emit_reminders_changed(&app);
    Ok(())
}
