//! Uygulama çalışma zamanı: paylaşılan durum, zaman yardımcıları ve olay adları.

pub mod availability;
pub mod focus;
pub mod legacy;
pub mod popup;
pub mod sandbox;
pub mod scheduler_loop;
pub mod speech;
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
use crate::engine::snooze::{awake_day, current_wake, next_wake};

pub use popup::{PopupPayload, current_popup, show_item, show_task};
pub use scheduler_loop::{candidates, spawn_scheduler};
pub use tray::build_tray;
pub use windows::{close_pill, close_popup, open_main};

pub struct AppState {
    pub db: Mutex<Connection>,
    /// Veritabanı ve yedeklerin durduğu klasör.
    pub data_dir: PathBuf,
    pub core: Mutex<SchedulerCore>,
    pub current_nudge: Mutex<Option<String>>,
    /// Gösterilen pop-up'ın içeriği (sayfa geç yüklenirse buradan alır; yeniden hesaplanmaz).
    pub current_payload: Mutex<Option<PopupPayload>>,
    /// "Bu kategoriyi çalış" ile açılan oturumun kategorisi; pop-up kapanınca temizlenir.
    pub review_deck: Mutex<Option<String>>,
    /// Sıradaki tekrar oturumu serbest tekrar mı (vadeye bakmaz, zamanlamayı değiştirmez).
    pub review_practice: Mutex<bool>,
}

pub const EV_TASKS_CHANGED: &str = "tasks:changed";
pub const EV_POPUP_SHOW: &str = "popup:show";
pub const EV_QUICKADD_FOCUS: &str = "quickadd:focus";
pub const EV_REMINDERS_CHANGED: &str = "reminders:changed";
pub const EV_DATA_RESTORED: &str = "data:restored";
pub const EV_SETTINGS_CHANGED: &str = "settings:changed";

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

/// Bu haftanın (Pazartesi) uyanık gününün başlangıcı.
pub fn week_start_unix(p: Option<&DayProfile>) -> i64 {
    let start = day_start_unix(p);
    let local = crate::clock::LocalClock::to_local(&crate::clock::SystemClock, start);
    let back = i64::from(chrono::Datelike::weekday(&local.date()).num_days_from_monday());
    local_to_unix(local - chrono::Duration::days(back))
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

/// Pop-up kapandı: zamanlayıcı ve içerik durumu temizlenir (pencereye dokunmaz).
pub fn clear_popup_state(state: &AppState) {
    lock(&state.core).on_closed(now_unix());
    *lock(&state.current_nudge) = None;
    *lock(&state.current_payload) = None;
    *lock(&state.review_deck) = None;
    *lock(&state.review_practice) = false;
}

/// İçinde bulunulan uyanık günün anahtarı (YYYY-AA-GG); profil yoksa takvim günü.
pub fn day_key(p: Option<&DayProfile>) -> String {
    let now = now_local();
    p.map_or_else(|| now.date(), |p| awake_day(now, p))
        .format("%Y-%m-%d")
        .to_string()
}

/// Bir sonraki uyanık günün anahtarı (akşam kapanışında "yarın").
pub fn next_day_key(p: &DayProfile) -> String {
    next_wake(now_local(), p)
        .date()
        .format("%Y-%m-%d")
        .to_string()
}

/// Geri yükleme sonrası: açık pop-up kapanır, zamanlayıcı sıfırdan başlar, arayüz her şeyi yeniden okur.
pub fn after_restore(app: &AppHandle) {
    let state = app.state::<AppState>();
    clear_popup_state(&state);
    *lock(&state.core) = SchedulerCore::default();
    close_popup(app);
    close_pill(app);
    for ev in [
        EV_DATA_RESTORED,
        focus::EV_FOCUS_CHANGED,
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
