//! Sistem tepsisi menüsü.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use super::availability::{self, MuteFor};
use super::focus;
use super::windows::open_main;

pub fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let h = app.handle();
    let busy = Submenu::with_items(
        h,
        "Müsait değilim",
        true,
        &[
            &MenuItem::with_id(h, "busy_30", "30 dakika", true, None::<&str>)?,
            &MenuItem::with_id(h, "busy_60", "1 saat", true, None::<&str>)?,
            &MenuItem::with_id(h, "busy_120", "2 saat", true, None::<&str>)?,
            &MenuItem::with_id(h, "busy_240", "4 saat", true, None::<&str>)?,
            &MenuItem::with_id(h, "busy_today", "Bugün boyunca", true, None::<&str>)?,
        ],
    )?;
    let menu = Menu::with_items(
        h,
        &[
            &MenuItem::with_id(h, "quick_add", "Hızlı ekle", true, None::<&str>)?,
            &MenuItem::with_id(h, "today", "Bugün", true, None::<&str>)?,
            &MenuItem::with_id(h, "focus", "Odak başlat", true, None::<&str>)?,
            &busy,
            &MenuItem::with_id(h, "available", "Müsaitim", true, None::<&str>)?,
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
        "busy_today" => {
            let _ = availability::mute(app, MuteFor::Today);
        }
        "available" => {
            let _ = availability::unmute(app);
        }
        id if id.starts_with("busy_") => {
            if let Ok(m) = id.trim_start_matches("busy_").parse() {
                let _ = availability::mute(app, MuteFor::Minutes(m));
            }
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
