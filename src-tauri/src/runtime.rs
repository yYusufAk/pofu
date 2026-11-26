//! Uygulama çalışma zamanı: durum, zamanlayıcı döngüsü, pencereler ve tray.

use std::sync::Mutex;
use std::time::Duration;

use chrono::{Local, NaiveDateTime, TimeZone, Utc};
use rusqlite::Connection;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{profile, tasks};
use crate::domain::{DayProfile, Task};
use crate::engine::daymap::{awake_len, window_at};
use crate::engine::scheduler::{SchedulerCore, TickCtx};
use crate::engine::score::Candidate;
use crate::engine::snooze::current_wake;
use crate::error::{AppError, AppResult};
use crate::platform::{SystemSignals, WindowsSignals};

pub struct AppState {
    pub db: Mutex<Connection>,
    pub core: Mutex<SchedulerCore>,
    pub current_nudge: Mutex<Option<String>>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PopupPayload {
    pub nudge_id: String,
    pub task: Task,
}

pub const EV_TASKS_CHANGED: &str = "tasks:changed";
pub const EV_POPUP_SHOW: &str = "popup:show";
pub const EV_QUICKADD_FOCUS: &str = "quickadd:focus";

const FIRST_TICK_DELAY: Duration = Duration::from_secs(8);
const PENDING_POLL: Duration = Duration::from_secs(5);
const IDLE_POLL: Duration = Duration::from_secs(30);

pub fn now_unix() -> i64 {
    Utc::now().timestamp()
}

pub fn now_local() -> NaiveDateTime {
    Local::now().naive_local()
}

pub fn local_to_unix(t: NaiveDateTime) -> i64 {
    Local.from_local_datetime(&t).earliest().map_or_else(|| t.and_utc().timestamp(), |d| d.timestamp())
}

/// Uyanık günün başlangıcı (son kalkış). Profil yoksa yerel gece yarısı.
pub fn day_start_unix(p: Option<&DayProfile>) -> i64 {
    let now = now_local();
    match p {
        Some(p) => local_to_unix(current_wake(now, p)),
        None => local_to_unix(now.date().and_hms_opt(0, 0, 0).unwrap_or(now)),
    }
}

/// Bugünün yatış saati (unix).
pub fn bedtime_unix(p: &DayProfile) -> i64 {
    local_to_unix(current_wake(now_local(), p) + chrono::Duration::minutes(i64::from(awake_len(p))))
}

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn emit_tasks_changed(app: &AppHandle) {
    let _ = app.emit(EV_TASKS_CHANGED, ());
}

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
    let cfg = app.config().app.windows.iter().find(|w| w.label == "main").cloned();
    if let Some(cfg) = cfg
        && let Ok(builder) = tauri::WebviewWindowBuilder::from_config(app, &cfg)
        && let Ok(w) = builder.build()
    {
        let _ = w.set_focus();
    }
}

/// Pop-up penceresini döndürür; kapatılmışsa yapılandırmadan yeniden oluşturur.
fn popup_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    if let Some(w) = app.get_webview_window("popup") {
        return Some(w);
    }
    let cfg = app.config().app.windows.iter().find(|w| w.label == "popup").cloned()?;
    tauri::WebviewWindowBuilder::from_config(app, &cfg).ok()?.build().ok()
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
            let _ = ShowWindow(HWND(h.0 as _), if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}

#[cfg(not(windows))]
fn set_popup_visible(w: &tauri::WebviewWindow, visible: bool) {
    let _ = if visible { w.show() } else { w.hide() };
}

/// Pop-up'ı odak çalmadan gösterir.
pub fn show_popup_no_activate(app: &AppHandle) -> bool {
    let Some(w) = popup_window(app) else { return false };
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

/// Görevi pop-up'ta gösterir ve nudge kaydı açar.
pub fn show_task(app: &AppHandle, task_id: &str) -> AppResult<()> {
    let state = app.state::<AppState>();
    let payload = {
        let db = lock(&state.db);
        let task = tasks::get(&db, task_id)?;
        let nudge_id = profile::log_nudge_shown(&db, task_id, now_unix())?;
        PopupPayload { nudge_id, task }
    };
    *lock(&state.current_nudge) = Some(payload.nudge_id.clone());
    if !show_popup_no_activate(app) {
        return Err(AppError::Other("popup window could not be created".into()));
    }
    app.emit_to("popup", EV_POPUP_SHOW, payload).map_err(|e| AppError::Other(e.to_string()))?;
    Ok(())
}

/// Şu an gösterilen pop-up (pop-up sayfası geç yüklenirse içeriği buradan alır).
pub fn current_popup(app: &AppHandle) -> AppResult<Option<PopupPayload>> {
    let state = app.state::<AppState>();
    let Some(task_id) = lock(&state.core).showing_task().map(str::to_owned) else { return Ok(None) };
    let Some(nudge_id) = lock(&state.current_nudge).clone() else { return Ok(None) };
    let task = tasks::get(&lock(&state.db), &task_id)?;
    Ok(Some(PopupPayload { nudge_id, task }))
}

pub fn candidates(db: &Connection, p: Option<&DayProfile>) -> AppResult<Vec<Candidate>> {
    let since = day_start_unix(p);
    tasks::list_open(db)?
        .into_iter()
        .map(|task| Ok(Candidate { shown_today: profile::nudges_shown_since(db, &task.id, since)?, task }))
        .collect()
}

fn scheduler_step(app: &AppHandle, signals: &mut WindowsSignals) -> Duration {
    let state = app.state::<AppState>();
    let (prof, settings, cands) = {
        let db = lock(&state.db);
        let Ok(Some(prof)) = profile::get_profile(&db) else { return IDLE_POLL };
        let settings = profile::get_settings(&db).unwrap_or_default();
        let cands = candidates(&db, Some(&prof)).unwrap_or_default();
        (prof, settings, cands)
    };
    let now_l = now_local();
    let ctx = TickCtx {
        now_unix: now_unix(),
        now_local: now_l,
        window: window_at(&prof, now_l.time()),
        intensity: settings.intensity,
        quiet_until: settings.quiet_until,
    };
    let snap = signals.snapshot();
    let popup_alive = app.get_webview_window("popup").is_some();
    let (req, pending) = {
        let mut core = lock(&state.core);
        core.release_if_stale(ctx.now_unix, popup_alive);
        let req = core.tick(&ctx, &cands, &snap);
        (req, core.is_pending())
    };
    if let Some(r) = req
        && show_task(app, &r.task_id).is_err() {
            lock(&state.core).on_closed(now_unix());
        }
    if pending { PENDING_POLL } else { IDLE_POLL }
}

pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_TICK_DELAY).await;
        let mut signals = WindowsSignals::new();
        loop {
            let delay = scheduler_step(&app, &mut signals);
            tokio::time::sleep(delay).await;
        }
    });
}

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
            &MenuItem::with_id(h, "quiet_hour", "1 saat sessiz", true, None::<&str>)?,
            &MenuItem::with_id(h, "stop_today", "Bugünlük dur", true, None::<&str>)?,
            &PredefinedMenuItem::separator(h)?,
            &MenuItem::with_id(h, "quit", "Çıkış", true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("hadi").tooltip("Hadi").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| match event.id.as_ref() {
        "quick_add" => open_main(app, true),
        "today" => open_main(app, false),
        "quiet_hour" => set_quiet_until(app, now_unix() + 3600),
        "stop_today" => {
            let bed = {
                let state = app.state::<AppState>();
                let db = lock(&state.db);
                profile::get_profile(&db).ok().flatten().map(|p| bedtime_unix(&p))
            };
            set_quiet_until(app, bed.unwrap_or_else(|| now_unix() + 6 * 3600));
        }
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            open_main(tray.app_handle(), false);
        }
    })
    .build(app)?;
    Ok(())
}
