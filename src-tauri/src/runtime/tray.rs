//! Sistem tepsisi menüsü.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use super::windows::open_main;
use super::{AppState, bedtime_unix, focus, lock, now_unix};
use crate::db::profile;

fn set_quiet_until(app: &AppHandle, until: i64) {
    let state = app.state::<AppState>();
    let db = lock(&state.db);
    if let Ok(mut s) = profile::get_settings(&db) {
        s.quiet_until = Some(until);
        let _ = profile::save_settings(&db, &s);
    }
}

pub fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let h = app.handle();
    let menu = Menu::with_items(
        h,
        &[
            &MenuItem::with_id(h, "quick_add", "Hızlı ekle", true, None::<&str>)?,
            &MenuItem::with_id(h, "today", "Bugün", true, None::<&str>)?,
            &MenuItem::with_id(h, "focus", "Odak başlat", true, None::<&str>)?,
            &MenuItem::with_id(h, "quiet_hour", "1 saat sessiz", true, None::<&str>)?,
            &MenuItem::with_id(h, "stop_today", "Bugünlük dur", true, None::<&str>)?,
            &PredefinedMenuItem::separator(h)?,
            &MenuItem::with_id(h, "quit", "Çıkış", true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("hadi")
        .tooltip(if super::sandbox::active() {
            "Hadi (test)"
        } else {
            "Hadi"
        })
        .menu(&menu)
        .show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| match event.id.as_ref() {
        "quick_add" => open_main(app, true),
        "today" => open_main(app, false),
        "focus" => focus::start_later(app, None, None),
        "quiet_hour" => set_quiet_until(app, now_unix() + 3600),
        "stop_today" => {
            let bed = {
                let state = app.state::<AppState>();
                let db = lock(&state.db);
                profile::get_profile(&db)
                    .ok()
                    .flatten()
                    .map(|p| bedtime_unix(&p))
            };
            set_quiet_until(app, bed.unwrap_or_else(|| now_unix() + 6 * 3600));
        }
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            open_main(tray.app_handle(), false);
        }
    })
    .build(app)?;
    Ok(())
}
