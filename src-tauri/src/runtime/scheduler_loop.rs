//! Zamanlayıcı döngüsü: her turda adayları toplar, `SchedulerCore`'u ilerletir, gerekirse pop-up açar.

use std::time::Duration;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::popup::show_task;
use super::{AppState, day_start_unix, lock, now_local, now_unix};
use crate::db::{profile, tasks};
use crate::domain::DayProfile;
use crate::engine::daymap::window_at;
use crate::engine::scheduler::{Item, ShowRequest, TickCtx};
use crate::engine::score::Candidate;
use crate::error::AppResult;
use crate::platform::{SystemSignals, WindowsSignals};

const FIRST_TICK_DELAY: Duration = Duration::from_secs(8);
const PENDING_POLL: Duration = Duration::from_secs(5);
const IDLE_POLL: Duration = Duration::from_secs(30);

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
        let req = core.tick(&ctx, &[], &cands, &snap);
        (req, core.is_pending())
    };
    if let Some(ShowRequest::Show(Item::Task(id))) = req
        && show_task(app, &id).is_err()
    {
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

