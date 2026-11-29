//! Pencere yönetimi: ana pencere async açılır; pop-up ve odak hapı ihtiyaçta oluşturulur, odak çalmadan gösterilir.

use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow};

use super::EV_QUICKADD_FOCUS;

const POPUP: &str = "popup";
const PILL: &str = "focus";
/// Hapın ekran kenarına uzaklığı (mantıksal piksel).
const PILL_MARGIN: f64 = 10.0;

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
    if let Some(w) = build(app, "main") {
        if super::sandbox::active() {
            let _ = w.set_title("Hadi (test)");
        }
        let _ = w.set_focus();
    }
}

/// Pencereyi yapılandırmadan oluşturur.
fn build(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    let cfg = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == label)
        .cloned()?;
    tauri::WebviewWindowBuilder::from_config(app, &cfg)
        .ok()?
        .build()
        .ok()
}

fn get_or_build(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    app.get_webview_window(label).or_else(|| build(app, label))
}

/// Pencereyi ham Win32 ile gösterir/gizler. Tauri'nin `show()` çağrısı pencereyi etkinleştirip odak çalar;
/// ham `SW_SHOWNOACTIVATE` ile gösterilen pencereyi de Tauri bilmediği için `hide()` atlanabilir — ikisi de ham yapılır.
#[cfg(windows)]
fn set_visible(w: &WebviewWindow, visible: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow};
    if let Ok(h) = w.hwnd() {
        // SAFETY: hwnd Tauri'nin canlı penceresine ait.
        unsafe {
            let _ = ShowWindow(
                HWND(h.0 as _),
                if visible { SW_SHOWNOACTIVATE } else { SW_HIDE },
            );
        }
    }
}

#[cfg(not(windows))]
fn set_visible(w: &WebviewWindow, visible: bool) {
    let _ = if visible { w.show() } else { w.hide() };
}

/// Araç penceresi: Alt+Tab listesinde görünmez (dakikalarca açık kalan hap için).
#[cfg(windows)]
fn hide_from_alt_tab(w: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
    if let Ok(h) = w.hwnd() {
        let h = HWND(h.0 as _);
        // SAFETY: hwnd Tauri'nin canlı penceresine ait; sadece genişletilmiş stil bitleri değişir.
        unsafe {
            let old = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let new = (old | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            if new != old {
                SetWindowLongPtrW(h, GWL_EXSTYLE, new);
            }
        }
    }
}

#[cfg(not(windows))]
fn hide_from_alt_tab(_w: &WebviewWindow) {}

/// Pop-up'ı verilen boyutta (mantıksal piksel), ortada ve odak çalmadan gösterir.
pub fn show_popup_no_activate(app: &AppHandle, size: (f64, f64)) -> bool {
    let Some(w) = get_or_build(app, POPUP) else {
        return false;
    };
    let _ = w.set_size(LogicalSize::new(size.0, size.1));
    let _ = w.center();
    set_visible(&w, true);
    let _ = w.set_always_on_top(true);
    true
}

/// Pop-up'ı kapatır ve webview'ını yok eder: hiç pencere kalmayınca WebView2 süreçleri de kapanır (boşta bellek ~0).
pub fn close_popup(app: &AppHandle) {
    destroy(app, POPUP);
}

fn destroy(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        set_visible(&w, false);
        let _ = w.destroy();
    }
}

/// Odak hapını görev çubuğunun üstünde, sağ alt köşede açar (zaten açıksa yerine dokunmaz).
pub fn show_pill(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PILL) {
        set_visible(&w, true);
        return;
    }
    let Some(w) = build(app, PILL) else {
        return;
    };
    if let (Ok(Some(m)), Ok(size)) = (w.primary_monitor(), w.outer_size()) {
        let area = m.work_area();
        let margin = (PILL_MARGIN * m.scale_factor()).round() as i32;
        let right = area.position.x + i32::try_from(area.size.width).unwrap_or(0);
        let bottom = area.position.y + i32::try_from(area.size.height).unwrap_or(0);
        let _ = w.set_position(PhysicalPosition::new(
            right - i32::try_from(size.width).unwrap_or(0) - margin,
            bottom - i32::try_from(size.height).unwrap_or(0) - margin,
        ));
    }
    hide_from_alt_tab(&w);
    set_visible(&w, true);
    let _ = w.set_always_on_top(true);
}

/// Tam ekran/sunum sırasında hap geçici olarak gizlenir.
pub fn set_pill_visible(app: &AppHandle, visible: bool) {
    if let Some(w) = app.get_webview_window(PILL) {
        set_visible(&w, visible);
    }
}

pub fn close_pill(app: &AppHandle) {
    destroy(app, PILL);
}
