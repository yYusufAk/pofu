//! Zamanlayıcı döngüsü: her turda adayları ve zamanı gelen hatırlatıcıları toplar, `SchedulerCore`'u ilerletir.

use std::time::Duration;

use chrono::{Datelike, NaiveDateTime};
use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager};

use super::popup::{show_item, toast_reminder};
use super::{
    AppState, bedtime_unix, clear_popup_state, day_key, day_start_unix, focus as focus_rt, lock,
    now_local, now_unix,
};
use crate::clock::{LocalClock, SystemClock};
use crate::db::{backup, cards, focus, profile, reminders, rituals, tasks};
use crate::domain::{DayProfile, Settings};
use crate::engine::daymap::{Window, minutes_since_wake, window_at, window_start};
use crate::engine::recurrence::{Rule, goal_due_today};
use crate::engine::scheduler::{FocusTick, ReminderDue, ReviewDue, Ritual, ShowRequest, TickCtx};
use crate::engine::score::Candidate;
use crate::engine::snooze::current_wake;
use crate::error::AppResult;
use crate::platform::{SystemSignals, WindowsSignals};

const FIRST_TICK_DELAY: Duration = Duration::from_secs(8);
const PENDING_POLL: Duration = Duration::from_secs(5);
const IDLE_POLL_SECS: i64 = 30;
/// "Haftada N kez" hedefleri esnektir: hedef saatten sonra en fazla 30 dk uygun an kollanır.
const GOAL_FLEX_SECS: u64 = 30 * 60;
/// Sabah planı kalkıştan sonraki bu kadar dakika içinde sorulur.
const MORNING_MIN: u16 = 240;
/// İkinci dalga haritada yoksa hedef saati: kalkıştan 9 saat sonra.
const GOAL_FALLBACK_OFFSET_MIN: u16 = 540;

pub fn candidates(db: &Connection, p: Option<&DayProfile>) -> AppResult<Vec<Candidate>> {
    let since = day_start_unix(p);
    let today = day_key(p);
    let day_end = p.map(bedtime_unix);
    tasks::list_open(db)?
        .into_iter()
        .map(|task| {
            Ok(Candidate {
                shown_today: profile::nudges_shown_since(db, &task.id, since)?,
                day_end: day_end.filter(|_| task.picked_day.as_deref() == Some(today.as_str())),
                task,
            })
        })
        .collect()
}

/// Zamanı gelmiş takvimli hatırlatıcılar + bugün sırası gelen "haftada N kez" hedefleri.
pub(super) fn reminder_dues(
    db: &Connection,
    prof: &DayProfile,
    now: i64,
    now_l: NaiveDateTime,
) -> AppResult<Vec<ReminderDue>> {
    let clk = SystemClock;
    let mut out: Vec<ReminderDue> = reminders::due(db, now)?
        .into_iter()
        .map(|r| ReminderDue {
            fire_at: r
                .snoozed_until
                .filter(|s| *s <= now)
                .or(r.next_fire_at)
                .unwrap_or(now),
            exact: r.flex_min.is_none(),
            flex_secs: r.flex_min.map_or(0, |m| u64::from(m) * 60),
            id: r.id,
        })
        .collect();

    let wake = current_wake(now_l, prof);
    let today = wake.date();
    let week_start = clk.to_unix(
        (today - chrono::Duration::days(i64::from(today.weekday().num_days_from_monday())))
            .and_time(chrono::NaiveTime::MIN),
    );
    let target = wake
        + chrono::Duration::minutes(i64::from(
            window_start(prof, Window::SecondWind).unwrap_or(GOAL_FALLBACK_OFFSET_MIN),
        ));
    let today_key = today.format("%Y-%m-%d").to_string();
    for g in reminders::active_goals(db)? {
        let Rule::Goal { per_week } = g.rule else {
            continue;
        };
        if g.snoozed_until.is_some_and(|s| s > now) || now_l < target {
            continue;
        }
        let done = reminders::goal_done_since(db, &g.id, week_start)?;
        let last = reminders::goal_last_done(db, &g.id)?
            .map(|t| current_wake(clk.to_local(t), prof).date());
        let skipped = g.skipped_day.as_deref() == Some(today_key.as_str());
        if goal_due_today(per_week, done, today, last, skipped) {
            out.push(ReminderDue {
                id: g.id,
                fire_at: clk.to_unix(target),
                exact: false,
                flex_secs: GOAL_FLEX_SECS,
            });
        }
    }
    Ok(out)
}

/// Bir sonraki tam saatli hatırlatıcıya kalan süre (en fazla 30 sn), geç kalmamak için.
fn idle_delay(db: &Connection, now: i64) -> Duration {
    let soonest = reminders::list(db)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| !r.paused)
        .filter_map(|r| r.next_fire_at)
        .filter(|f| *f > now)
        .min();
    let secs = soonest.map_or(IDLE_POLL_SECS, |f| (f - now).clamp(1, IDLE_POLL_SECS));
    Duration::from_secs(secs.unsigned_abs())
}

/// Sabah planı kalkıştan sonraki ilk 4 saatte, akşam kapanışı yavaşlama penceresinde sorulur.
fn ritual_due(
    db: &Connection,
    prof: &DayProfile,
    settings: &Settings,
    window: Window,
    now: i64,
    now_l: NaiveDateTime,
) -> Option<Ritual> {
    let day_start = day_start_unix(Some(prof));
    let due = |kind| rituals::is_due(db, kind, day_start, now).unwrap_or(false);
    if settings.evening_close && window == Window::WindDown {
        due("evening").then_some(Ritual::Evening)
    } else if settings.morning_plan
        && window != Window::Quiet
        && minutes_since_wake(prof, now_l.time()) < MORNING_MIN
    {
        due("morning").then_some(Ritual::Morning)
    } else {
        None
    }
}

fn scheduler_step(app: &AppHandle, signals: &mut WindowsSignals) -> Duration {
    let state = app.state::<AppState>();
    let now = now_unix();
    let now_l = now_local();
    let (prof, settings, cands, dues, idle, review, session, ritual) = {
        let db = lock(&state.db);
        let Ok(Some(prof)) = profile::get_profile(&db) else {
            return Duration::from_secs(IDLE_POLL_SECS.unsigned_abs());
        };
        let settings = profile::get_settings(&db).unwrap_or_default();
        let cands = candidates(&db, Some(&prof)).unwrap_or_default();
        let dues = reminder_dues(&db, &prof, now, now_l).unwrap_or_default();
        let review = cards::counts(
            &db,
            now,
            day_start_unix(Some(&prof)),
            settings.new_per_day,
            None,
        )
        .map(|k| ReviewDue {
            cards_ready: k.due + k.new_available,
            relearn_ready: cards::relearn_count(&db, now).unwrap_or(0),
            exam_ready: cards::exam_ready(&db, &SystemClock, now, day_start_unix(Some(&prof)))
                .unwrap_or(0),
        })
        .ok();
        let window = window_at(&prof, now_l.time());
        let ritual = ritual_due(&db, &prof, &settings, window, now, now_l);
        let session = focus::active(&db).unwrap_or(None);
        let mut idle = idle_delay(&db, now);
        if let Some(s) = session.as_ref().filter(|s| s.paused_at.is_none()) {
            // Sayaç bitince soru gecikmesin.
            let left = (s.target_secs() - s.elapsed(now)).clamp(1, IDLE_POLL_SECS);
            idle = idle.min(Duration::from_secs(left.unsigned_abs()));
        }
        (prof, settings, cands, dues, idle, review, session, ritual)
    };
    let ctx = TickCtx {
        now_unix: now,
        now_local: now_l,
        window: window_at(&prof, now_l.time()),
        intensity: settings.intensity,
        quiet_until: settings.quiet_until,
        focus: session.as_ref().map(|s| FocusTick {
            id: s.id.clone(),
            over: s.is_over(now),
        }),
        ritual,
        welcome: settings.welcome_summary,
    };
    let snap = signals.snapshot();
    focus_rt::sync_pill(app, session.is_some(), &snap);
    let popup_alive = app.get_webview_window("popup").is_some();
    let (req, pending) = {
        let mut core = lock(&state.core);
        core.release_if_stale(ctx.now_unix, popup_alive);
        let req = core.tick_with_review(&ctx, &dues, review.as_ref(), &cands, &snap);
        (req, core.is_pending())
    };
    match req {
        Some(ShowRequest::Show(item)) => {
            // Zamanlayıcının açtığı oturum her zaman tüm kategorilerden gelir.
            *lock(&state.review_deck) = None;
            if show_item(app, &item).is_err() {
                clear_popup_state(&state);
            }
        }
        Some(ShowRequest::Toast(id)) => {
            let _ = toast_reminder(app, &id);
        }
        None => {}
    }
    let asking = ctx.focus.as_ref().is_some_and(|f| f.over);
    if pending || !dues.is_empty() || asking || ctx.ritual.is_some() {
        PENDING_POLL
    } else {
        idle
    }
}

/// Günde bir kez otomatik yedek. Hata olursa (disk dolu vb.) sessizce geçilir, ertesi gün yeniden denenir.
fn auto_backup(app: &AppHandle, done_for: &mut Option<chrono::NaiveDate>) {
    let now = now_local();
    if *done_for == Some(now.date()) {
        return;
    }
    *done_for = Some(now.date());
    let state = app.state::<AppState>();
    let dir = state.data_dir.join(backup::DIR);
    let made = backup::create_auto_if_needed(&lock(&state.db), &dir, now);
    if matches!(made, Ok(Some(_))) {
        let _ = app.emit(crate::commands::backup::EV_BACKUPS_CHANGED, ());
    }
}

pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_TICK_DELAY).await;
        let mut signals = WindowsSignals::new();
        let mut backup_day = None;
        loop {
            auto_backup(&app, &mut backup_day);
            let delay = scheduler_step(&app, &mut signals);
            tokio::time::sleep(delay).await;
        }
    });
}
