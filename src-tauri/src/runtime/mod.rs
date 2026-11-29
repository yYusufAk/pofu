//! Uygulama çalışma zamanı: paylaşılan durum, zaman yardımcıları ve olay adları.

pub mod popup;
pub mod sandbox;
pub mod scheduler_loop;
pub mod tray;
pub mod windows;

use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{Local, NaiveDateTime, Utc};
use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager};

use crate::domain::DayProfile;
use crate::engine::daymap::awake_len;
use crate::engine::scheduler::SchedulerCore;
use crate::engine::snooze::current_wake;

pub use popup::{PopupPayload, current_popup, show_item, show_task};
pub use scheduler_loop::{candidates, spawn_scheduler};
pub use tray::build_tray;
pub use windows::{close_popup, open_main};

pub struct AppState {
    pub db: Mutex<Connection>,
    /// Veritabanı ve yedeklerin durduğu klasör.
    pub data_dir: PathBuf,
    pub core: Mutex<SchedulerCore>,
    pub current_nudge: Mutex<Option<String>>,
    /// "Bu kategoriyi çalış" ile açılan oturumun kategorisi; pop-up kapanınca temizlenir.
    pub review_deck: Mutex<Option<String>>,
}

pub const EV_TASKS_CHANGED: &str = "tasks:changed";
pub const EV_POPUP_SHOW: &str = "popup:show";
pub const EV_QUICKADD_FOCUS: &str = "quickadd:focus";
pub const EV_REMINDERS_CHANGED: &str = "reminders:changed";
pub const EV_DATA_RESTORED: &str = "data:restored";

pub fn now_unix() -> i64 {
    Utc::now().timestamp()
}

pub fn now_local() -> NaiveDateTime {
    Local::now().naive_local()
}

pub fn local_to_unix(t: NaiveDateTime) -> i64 {
    crate::clock::local_to_unix_in(&Local, t)
}

/// Uyanık günün başlangıcı (son kalkış). Profil yoksa yerel gece yarısı.
pub fn day_start_unix(p: Option<&DayProfile>) -> i64 {
    let now = now_local();
    match p {
        Some(p) => local_to_unix(current_wake(now, p)),
        None => local_to_unix(now.date().and_hms_opt(0, 0, 0).unwrap_or(now)),
    }
}

/// Bugünün yatış saati (unix).
pub fn bedtime_unix(p: &DayProfile) -> i64 {
    local_to_unix(current_wake(now_local(), p) + chrono::Duration::minutes(i64::from(awake_len(p))))
}

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn emit_reminders_changed(app: &AppHandle) {
    let _ = app.emit(EV_REMINDERS_CHANGED, ());
}

/// Geri yükleme sonrası: açık pop-up kapanır, zamanlayıcı sıfırdan başlar, arayüz her şeyi yeniden okur.
pub fn after_restore(app: &AppHandle) {
    let state = app.state::<AppState>();
    *lock(&state.core) = SchedulerCore::default();
    *lock(&state.current_nudge) = None;
    *lock(&state.review_deck) = None;
    close_popup(app);
    for ev in [
        EV_DATA_RESTORED,
        EV_TASKS_CHANGED,
        EV_REMINDERS_CHANGED,
        crate::commands::cards::EV_CARDS_CHANGED,
        crate::commands::backup::EV_BACKUPS_CHANGED,
    ] {
        let _ = app.emit(ev, ());
    }
}

pub fn emit_tasks_changed(app: &AppHandle) {
    let _ = app.emit(EV_TASKS_CHANGED, ());
}
