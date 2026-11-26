//! Pop-up içeriği: gösterilecek öğeyi hazırlar, nudge kaydı açar ve pop-up penceresine gönderir.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use super::windows::show_popup_no_activate;
use super::{AppState, EV_POPUP_SHOW, emit_reminders_changed, lock, now_unix};
use crate::clock::SystemClock;
use crate::db::{profile, reminders, tasks};
use crate::domain::{Reminder, Task};
use crate::engine::scheduler::Item;
use crate::error::{AppError, AppResult};

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PopupItem {
    Task { task: Task },
    Reminder { reminder: Reminder },
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PopupPayload {
    pub nudge_id: String,
    pub item: PopupItem,
}

fn load(db: &rusqlite::Connection, item: &Item) -> AppResult<PopupItem> {
    Ok(match item {
        Item::Task(id) => PopupItem::Task {
            task: tasks::get(db, id)?,
        },
        Item::Reminder(id) => PopupItem::Reminder {
            reminder: reminders::get(db, id)?,
        },
    })
}

fn kind_and_id(item: &Item) -> (&'static str, &str) {
    match item {
        Item::Task(id) => ("task", id),
        Item::Reminder(id) => ("reminder", id),
    }
}

/// Öğeyi pop-up'ta gösterir, nudge kaydı açar; hatırlatıcıysa bir sonraki oluşuma ilerletir.
pub fn show_item(app: &AppHandle, item: &Item) -> AppResult<()> {
    let state = app.state::<AppState>();
    let payload = {
        let db = lock(&state.db);
        let content = load(&db, item)?;
        let (kind, id) = kind_and_id(item);
        let now = now_unix();
        let nudge_id = profile::log_nudge_shown(&db, kind, id, now)?;
        if let Item::Reminder(rid) = item {
            reminders::mark_shown(&db, rid, &SystemClock, now)?;
        }
        PopupPayload {
            nudge_id,
            item: content,
        }
    };
    *lock(&state.current_nudge) = Some(payload.nudge_id.clone());
    if matches!(item, Item::Reminder(_)) {
        emit_reminders_changed(app);
    }
    if !show_popup_no_activate(app) {
        return Err(AppError::Other("popup window could not be created".into()));
    }
    app.emit_to("popup", EV_POPUP_SHOW, payload)
        .map_err(|e| AppError::Other(e.to_string()))?;
    Ok(())
}

pub fn show_task(app: &AppHandle, task_id: &str) -> AppResult<()> {
    show_item(app, &Item::Task(task_id.to_owned()))
}

/// Tam ekran/sunum sırasında tam saatli hatırlatıcı: Windows köşe bildirimi.
pub fn toast_reminder(app: &AppHandle, reminder_id: &str) -> AppResult<()> {
    let state = app.state::<AppState>();
    let title = {
        let db = lock(&state.db);
        let r = reminders::get(&db, reminder_id)?;
        let now = now_unix();
        let nudge = profile::log_nudge_shown(&db, "reminder", reminder_id, now)?;
        profile::log_nudge_action(&db, &nudge, "toast", now)?;
        reminders::mark_shown(&db, reminder_id, &SystemClock, now)?;
        r.title
    };
    emit_reminders_changed(app);
    app.notification()
        .builder()
        .title(title)
        .body("Hadi! Tam zamanı.")
        .show()
        .map_err(|e| AppError::Other(e.to_string()))
}

/// Şu an gösterilen pop-up (pop-up sayfası geç yüklenirse içeriği buradan alır).
pub fn current_popup(app: &AppHandle) -> AppResult<Option<PopupPayload>> {
    let state = app.state::<AppState>();
    let Some(item) = lock(&state.core).showing_item().cloned() else {
        return Ok(None);
    };
    let Some(nudge_id) = lock(&state.current_nudge).clone() else {
        return Ok(None);
    };
    let content = load(&lock(&state.db), &item)?;
    Ok(Some(PopupPayload {
        nudge_id,
        item: content,
    }))
}
