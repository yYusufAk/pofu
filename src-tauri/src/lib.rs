pub mod commands;
pub mod db;
pub mod domain;
pub mod engine;
pub mod error;
pub mod platform;
pub mod runtime;

use std::sync::Mutex;

use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::engine::scheduler::SchedulerCore;
use crate::runtime::{AppState, EV_QUICKADD_FOCUS, open_main};

const QUICK_ADD_SHORTCUT: &str = "ctrl+alt+space";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| open_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        open_main(app);
                        let _ = app.emit(EV_QUICKADD_FOCUS, ());
                    }
                })
                .build(),
        )
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let conn = db::open(&dir.join("hadi.db")).map_err(|e| Box::new(std::io::Error::other(e.to_string())))?;
            app.manage(AppState { db: Mutex::new(conn), core: Mutex::new(SchedulerCore::default()), current_nudge: Mutex::new(None) });
            runtime::build_tray(app)?;
            let _ = app.global_shortcut().register(QUICK_ADD_SHORTCUT);
            runtime::spawn_scheduler(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Pop-up hep canlı kalır: kapatma isteği (ör. Alt+F4) gizlemeye çevrilir ve görev "kapandı" sayılır.
            if window.label() == "popup"
                && let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let app = window.app_handle();
                    runtime::lock(&app.state::<AppState>().core).on_closed(runtime::now_unix());
                    runtime::hide_popup(app);
                }
        })
        .invoke_handler(tauri::generate_handler![
            commands::tasks_list,
            commands::task_create,
            commands::task_update,
            commands::task_complete,
            commands::task_reopen,
            commands::task_delete,
            commands::profile_get,
            commands::profile_save,
            commands::daymap_today,
            commands::settings_get,
            commands::settings_save,
            commands::autostart_enable,
            commands::autostart_is_enabled,
            commands::popup_action,
            commands::popup_save_first_step,
            commands::popup_close,
            commands::popup_current,
            commands::dev_trigger_now,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Hadi");

    app.run(|_app, event| {
        if let RunEvent::ExitRequested { code: None, api, .. } = event {
            api.prevent_exit();
        }
    });
}
