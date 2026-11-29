//! Pencere yönetimi: ana pencere async açılır, pop-up ihtiyaçta oluşturulur ve odak çalmadan gösterilir.

use tauri::{AppHandle, Emitter, Manager};

use super::EV_QUICKADD_FOCUS;

/// Ana pencereyi açar (yoksa yeniden oluşturur). Windows'ta pencere oluşturmak olay işleyicilerinde/senkron
/// komutlarda kilitlenebildiği için iş her zaman async görevde yapılır.
pub fn open_main(app: &AppHandle, focus_quick_add: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        open_main_now(&app);
        if focus_quick_add {
            let _ = app.emit(EV_QUICKADD_FOCUS, ());
        }
    });
}

fn open_main_now(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let cfg = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .cloned();
    if let Some(cfg) = cfg
        && let Ok(builder) = tauri::WebviewWindowBuilder::from_config(app, &cfg)
        && let Ok(w) = builder.build()
    {
        if super::sandbox::active() {
            let _ = w.set_title("Hadi (test)");
        }
        let _ = w.set_focus();
    }
}

/// Pop-up penceresini döndürür; kapatılmışsa yapılandırmadan yeniden oluşturur.
fn popup_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    if let Some(w) = app.get_webview_window("popup") {
        return Some(w);
    }
    let cfg = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "popup")
        .cloned()?;
    tauri::WebviewWindowBuilder::from_config(app, &cfg)
        .ok()?
        .build()
        .ok()
}

/// Pop-up'ı ham Win32 ile gösterir/gizler. Tauri'nin `show()` çağrısı pencereyi etkinleştirip odak çalar;
/// ham `SW_SHOWNOACTIVATE` ile gösterilen pencereyi de Tauri bilmediği için `hide()` atlanabilir — ikisi de ham yapılır.
#[cfg(windows)]
fn set_popup_visible(w: &tauri::WebviewWindow, visible: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow};
    if let Ok(h) = w.hwnd() {
        // SAFETY: hwnd Tauri'nin canlı pop-up penceresine ait.
        unsafe {
            let _ = ShowWindow(
                HWND(h.0 as _),
                if visible { SW_SHOWNOACTIVATE } else { SW_HIDE },
            );
        }
    }
}

#[cfg(not(windows))]
fn set_popup_visible(w: &tauri::WebviewWindow, visible: bool) {
    let _ = if visible { w.show() } else { w.hide() };
}

/// Pop-up'ı odak çalmadan gösterir.
pub fn show_popup_no_activate(app: &AppHandle) -> bool {
    let Some(w) = popup_window(app) else {
        return false;
    };
    let _ = w.center();
    set_popup_visible(&w, true);
    let _ = w.set_always_on_top(true);
    true
}

/// Pop-up'ı kapatır ve webview'ını yok eder: hiç pencere kalmayınca WebView2 süreçleri de kapanır (boşta bellek ~0).
pub fn close_popup(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("popup") {
        set_popup_visible(&w, false);
        let _ = w.destroy();
    }
}
