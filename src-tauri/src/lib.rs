pub mod clock;
pub mod commands;
pub mod db;
pub mod domain;
pub mod engine;
pub mod error;
pub mod platform;
pub mod runtime;

use std::sync::Mutex;

use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::engine::scheduler::SchedulerCore;
use crate::runtime::{AppState, open_main, sandbox};

const QUICK_ADD_SHORTCUT: &str = "ctrl+alt+space";
const AUTOSTART_ARG: &str = "--autostart";

/// Otomatik başlatma açıksa kayıttaki yolu bu exe'ye tazeler (uygulama taşınmış ya da kurulum dosyasıyla
/// yeni yere kurulmuş olabilir). Kapalıysa dokunmaz. Eski adla ("Hadi") kalmış kayıt yeni ada taşınır.
fn refresh_autostart(app: &tauri::AppHandle) {
    if cfg!(debug_assertions) || sandbox::active() {
        return;
    }
    let had_legacy = runtime::legacy::take_legacy_autostart();
    let auto = app.autolaunch();
    if had_legacy || auto.is_enabled().unwrap_or(false) {
        let _ = auto.enable();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    if !sandbox::active() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            open_main(app, false)
        }));
    }
    let app = builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        open_main(app, true);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let dir = match sandbox::data_dir_override() {
                Some(d) => d,
                None => app.path().app_data_dir()?,
            };
            let conn = db::open(&dir.join("hadi.db"))
                .map_err(|e| Box::new(std::io::Error::other(e.to_string())))?;
            let _ = db::focus::abandon_stale(&conn, runtime::now_unix());
            app.manage(AppState {
                db: Mutex::new(conn),
                data_dir: dir,
                core: Mutex::new(SchedulerCore::default()),
                current_nudge: Mutex::new(None),
                current_payload: Mutex::new(None),
                review_deck: Mutex::new(None),
                review_practice: Mutex::new(false),
            });
            refresh_autostart(app.handle());
            runtime::build_tray(app)?;
            if !sandbox::active() {
                let _ = app.global_shortcut().register(QUICK_ADD_SHORTCUT);
            }
            runtime::spawn_scheduler(app.handle().clone());
            // Windows açılışında (otomatik başlatma) sadece tray'de sessizce başla; elle açılışta ana pencereyi göster.
            if !std::env::args().any(|a| a == AUTOSTART_ARG) {
                open_main(app.handle(), false);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Pop-up kullanıcı tarafından kapatılırsa (ör. Alt+F4) görev "kapandı" sayılır; bir sonraki gösterimde yeniden oluşturulur.
            if window.label() == "popup" && matches!(event, WindowEvent::CloseRequested { .. }) {
                let app = window.app_handle();
                runtime::clear_popup_state(&app.state::<AppState>());
            }
            // Hap kapatılırsa odak da biter.
            if window.label() == "focus" && matches!(event, WindowEvent::CloseRequested { .. }) {
                let app = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = runtime::focus::finish(&app, "stopped");
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::tasks::tasks_list,
            commands::tasks::task_create,
            commands::tasks::task_update,
            commands::tasks::task_complete,
            commands::tasks::task_reopen,
            commands::tasks::task_delete,
            commands::tasks::tasks_archive,
            commands::tasks::task_set_time,
            commands::profile::profile_get,
            commands::profile::profile_save,
            commands::profile::daymap_today,
            commands::profile::settings_get,
            commands::profile::settings_save,
            commands::profile::settings_set_typed,
            commands::profile::learn_reset,
            commands::profile::autostart_enable,
            commands::profile::autostart_is_enabled,
            commands::profile::autostart_disable,
            commands::profile::profile_set_times,
            commands::popup::popup_action,
            commands::popup::popup_save_first_step,
            commands::popup::popup_close,
            commands::popup::popup_current,
            commands::popup::popup_start_review,
            commands::popup::dev_trigger_now,
            commands::focus::focus_current,
            commands::focus::focus_start,
            commands::focus::focus_toggle_pause,
            commands::focus::focus_end,
            commands::focus::focus_checkin,
            commands::ritual::ritual_morning_save,
            commands::ritual::ritual_evening_save,
            commands::ritual::ritual_answer,
            commands::ritual::task_pick,
            commands::reminders::reminders_list,
            commands::reminders::reminder_create,
            commands::reminders::reminder_update,
            commands::reminders::reminder_set_paused,
            commands::reminders::reminder_delete,
            commands::reminders::reminder_preview,
            commands::reminders::popup_reminder_action,
            commands::cards::cards_list,
            commands::cards::cards_counts,
            commands::cards::card_create,
            commands::cards::cards_create_many,
            commands::cards::card_update,
            commands::cards::card_delete,
            commands::cards::review_answer,
            commands::cards::review_practice_answer,
            commands::cards::review_start_now,
            commands::cards::cards_import,
            commands::cards::cards_export_csv,
            commands::cards::decks_list,
            commands::cards::deck_create,
            commands::cards::deck_rename,
            commands::cards::deck_delete,
            commands::cards::card_set_deck,
            commands::cards::deck_set_exam,
            commands::backup::backups_list,
            commands::backup::backup_now,
            commands::backup::backup_restore,
            commands::backup::backup_restore_json,
            commands::backup::backup_json,
            commands::backup::backup_open_folder,
            commands::progress::progress_summary,
            commands::speech::speak_english,
            commands::availability::availability_get,
            commands::availability::mute_set,
            commands::availability::mute_clear,
            commands::availability::popup_busy,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Pofu");

    app.run(|_app, event| {
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
