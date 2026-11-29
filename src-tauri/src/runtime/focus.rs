//! Odak oturumunu başlatma/bitirme: veritabanı, hap penceresi ve olaylar birlikte.

use tauri::{AppHandle, Emitter, Manager};

use super::windows::{close_pill, set_pill_visible, show_pill};
use super::{AppState, emit_tasks_changed, lock, now_unix};
use crate::db::{focus, profile, tasks};
use crate::engine::delivery::{Signals, SystemMode};
use crate::engine::focus::{FocusSession, Phase};
use crate::error::AppResult;

pub const EV_FOCUS_CHANGED: &str = "focus:changed";
const FREE_TITLE: &str = "Odak";

pub fn emit_changed(app: &AppHandle) {
    let _ = app.emit(EV_FOCUS_CHANGED, ());
}

/// Odak başlatır. Görevliyse görev "başladı" sayılır. `minutes` yoksa ayardaki süre; 0 = serbest.
/// Hap penceresi oluşturduğu için sadece async bağlamdan çağrılmalı.
pub fn start(
    app: &AppHandle,
    task_id: Option<&str>,
    minutes: Option<u16>,
) -> AppResult<FocusSession> {
    let state = app.state::<AppState>();
    let now = now_unix();
    let session = {
        let db = lock(&state.db);
        let mins = match minutes {
            Some(m) => m,
            None => profile::get_settings(&db)?.focus_min,
        };
        let title = match task_id {
            Some(id) => tasks::mark_started(&db, id, now)?.title,
            None => FREE_TITLE.to_owned(),
        };
        focus::start(&db, task_id, &title, Phase::Work, i64::from(mins) * 60, now)?
    };
    show_pill(app);
    emit_changed(app);
    emit_tasks_changed(app);
    Ok(session)
}

/// Senkron komut ve olay işleyicileri için: pencereyi async görevde açar.
pub fn start_later(app: &AppHandle, task_id: Option<String>, minutes: Option<u16>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = start(&app, task_id.as_deref(), minutes);
    });
}

/// Aynı iş için mola başlatır (hap mola sayar).
pub fn start_break(app: &AppHandle, from: &FocusSession) -> AppResult<FocusSession> {
    let state = app.state::<AppState>();
    let session = {
        let db = lock(&state.db);
        let mins = profile::get_settings(&db)?.break_min;
        focus::start(
            &db,
            from.task_id.as_deref(),
            &from.title,
            Phase::Break,
            i64::from(mins) * 60,
            now_unix(),
        )?
    };
    show_pill(app);
    emit_changed(app);
    Ok(session)
}

/// Etkin oturumu bitirir ve hapı kapatır. "done" ise görevi de tamamlar.
pub fn finish(app: &AppHandle, outcome: &str) -> AppResult<Option<FocusSession>> {
    let state = app.state::<AppState>();
    let now = now_unix();
    let ended = {
        let db = lock(&state.db);
        let ended = focus::end_active(&db, outcome, now)?;
        if outcome == "done"
            && let Some(id) = ended.as_ref().and_then(|s| s.task_id.as_deref())
        {
            // Görev bu arada silinmiş olabilir; oturum yine de biter.
            let _ = tasks::complete(&db, id, now);
        }
        ended
    };
    close_pill(app);
    emit_changed(app);
    emit_tasks_changed(app);
    Ok(ended)
}

/// Görev başka yerden bitirildi ya da silindi: ona odaklanılıyorsa sayaç da kapanır.
/// Senkron komutlardan çağrılır; pencereyi async görevde kapatır.
pub fn task_gone(app: &AppHandle, task_id: &str) {
    let state = app.state::<AppState>();
    let focused = focus::active(&lock(&state.db))
        .ok()
        .flatten()
        .is_some_and(|s| s.task_id.as_deref() == Some(task_id));
    if focused {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = finish(&app, "task_gone");
        });
    }
}

/// Her zamanlayıcı turunda: oturum varsa hap açık (tam ekranda gizli), yoksa kapalı olsun.
pub fn sync_pill(app: &AppHandle, active: bool, s: &Signals) {
    if !active {
        // Bu tur okunduktan sonra odak başlamış olabilir: kapatmadan önce bir daha bak.
        let state = app.state::<AppState>();
        let started = focus::active(&lock(&state.db)).is_ok_and(|s| s.is_some());
        if !started {
            close_pill(app);
        }
    } else if matches!(s.mode, SystemMode::Fullscreen | SystemMode::Presentation) {
        set_pill_visible(app, false);
    } else {
        show_pill(app);
    }
}
