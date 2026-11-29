use chrono::Duration;
use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::clock::{LocalClock, SystemClock};
use crate::db::{profile, reminders};
use crate::domain::{NewReminder, Reminder, ReminderPatch};
use crate::engine::recurrence::{Rule, next_after, validate};
use crate::engine::snooze::skip_bounds;
use crate::error::AppResult;
use crate::runtime::{AppState, emit_reminders_changed, lock, now_local, now_unix};

const PREVIEW_COUNT: usize = 3;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReminderAction {
    Done,
    Snooze5,
    Snooze10,
    SkipToday,
}

impl ReminderAction {
    fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Snooze5 => "snooze",
            Self::Snooze10 => "snooze",
            Self::SkipToday => "skip_today",
        }
    }
}

#[tauri::command]
pub fn reminders_list(state: State<'_, AppState>) -> AppResult<Vec<Reminder>> {
    reminders::list(&lock(&state.db))
}

#[tauri::command]
pub fn reminder_create(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewReminder,
) -> AppResult<Reminder> {
    let r = reminders::create(&lock(&state.db), input, &SystemClock, now_unix())?;
    emit_reminders_changed(&app);
    Ok(r)
}

#[tauri::command]
pub fn reminder_update(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    patch: ReminderPatch,
) -> AppResult<Reminder> {
    let r = reminders::update(&lock(&state.db), &id, patch, &SystemClock, now_unix())?;
    emit_reminders_changed(&app);
    Ok(r)
}

#[tauri::command]
pub fn reminder_set_paused(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    paused: bool,
) -> AppResult<Reminder> {
    let r = reminders::set_paused(&lock(&state.db), &id, paused, &SystemClock, now_unix())?;
    emit_reminders_changed(&app);
    Ok(r)
}

#[tauri::command]
pub fn reminder_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    reminders::soft_delete(&lock(&state.db), &id, now_unix())?;
    emit_reminders_changed(&app);
    Ok(())
}

/// Kural için sonraki 3 oluşum (unix). Goal kuralında boş.
#[tauri::command]
pub fn reminder_preview(rule: Rule) -> AppResult<Vec<i64>> {
    validate(&rule)?;
    let mut out = Vec::with_capacity(PREVIEW_COUNT);
    let mut after = now_local();
    while out.len() < PREVIEW_COUNT {
        let Some(t) = next_after(&rule, after) else {
            break;
        };
        out.push(SystemClock.to_unix(t));
        after = t;
    }
    if matches!(rule, Rule::Once { .. }) && out.is_empty() {
        return Err(crate::error::AppError::Validation(
            "rule: once in the past".into(),
        ));
    }
    Ok(out)
}

#[tauri::command]
pub fn popup_reminder_action(
    app: AppHandle,
    state: State<'_, AppState>,
    reminder_id: String,
    action: ReminderAction,
    nudge_id: Option<String>,
) -> AppResult<()> {
    let now = now_unix();
    {
        let db = lock(&state.db);
        reminders::get(&db, &reminder_id)?;
        match action {
            ReminderAction::Done => {
                reminders::advance_if_past(&db, &reminder_id, &SystemClock, now)?;
            }
            ReminderAction::Snooze5 => {
                reminders::snooze(&db, &reminder_id, now + 5 * 60, now)?;
            }
            ReminderAction::Snooze10 => {
                reminders::snooze(&db, &reminder_id, now + 10 * 60, now)?;
            }
            ReminderAction::SkipToday => {
                let now_l = now_local();
                let (today, next_day) = match profile::get_profile(&db)? {
                    Some(p) => skip_bounds(now_l, &p),
                    None => (
                        now_l.date(),
                        (now_l.date() + Duration::days(1)).and_time(chrono::NaiveTime::MIN),
                    ),
                };
                reminders::skip_today(&db, &reminder_id, today, next_day, &SystemClock, now)?;
            }
        }
        // Hoş geldin özetinde her satırın kendi kaydı vardır; tek hatırlatıcıda açık pop-up'ınki.
        if let Some(n) = nudge_id.or_else(|| lock(&state.current_nudge).clone()) {
            profile::log_nudge_action(&db, &n, action.as_str(), now)?;
        }
    }
    emit_reminders_changed(&app);
    Ok(())
}
