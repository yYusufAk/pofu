//! Zamanlayıcı döngüsü: her turda adayları ve zamanı gelen hatırlatıcıları toplar, `SchedulerCore`'u ilerletir.

use std::time::Duration;

use chrono::{Datelike, NaiveDateTime};
use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager};

use super::popup::{show_item, toast_reminder};
use super::{
    AppState, EV_SETTINGS_CHANGED, availability, bedtime_unix, clear_popup_state, day_key,
    day_start_unix, focus as focus_rt, lock, now_local, now_unix,
};
use crate::clock::{LocalClock, SystemClock};
use crate::db::{backup, cards, focus, learn, profile, reminders, rituals, tasks};
use crate::domain::{DayProfile, Settings, Task};
use crate::engine::daymap::{Window, minutes_since_wake, window_at, window_start};
use crate::engine::delivery::{AWAY_SECS, SystemMode};
use crate::engine::learn::Learned;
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

/// İleriki bir güne ayrılmış iş (akşam kapanışında "yarının ilk işi") o güne kadar hatırlatılmaz;
/// son tarihi bugün doluyorsa yine hatırlatılır.
fn set_aside(t: &Task, today: &str, day_end: Option<i64>) -> bool {
    let later = t.picked_day.as_deref().is_some_and(|d| d > today);
    let due_today = match (t.due_at, day_end) {
        (Some(due), Some(end)) => due <= end,
        _ => false,
    };
    later && !due_today
}

/// `learned`: öğrenilmiş saat tablosu (varsa şu anki saatin çarpanı uygulanır).
pub fn candidates(
    db: &Connection,
    p: Option<&DayProfile>,
    learned: Option<&Learned>,
) -> AppResult<Vec<Candidate>> {
    let minute = p.map(|p| minutes_since_wake(p, now_local().time()));
    let since = day_start_unix(p);
    let today = day_key(p);
    let day_end = p.map(bedtime_unix);
    tasks::list_open(db)?
        .into_iter()
        .filter(|t| !set_aside(t, &today, day_end))
        .map(|task| {
            Ok(Candidate {
                shown_today: profile::nudges_shown_since(db, &task.id, since)?,
                day_end: day_end.filter(|_| task.picked_day.as_deref() == Some(today.as_str())),
                learned: match (learned, minute) {
                    (Some(l), Some(m)) => l.multiplier(m, task.difficulty),
                    _ => 1.0,
                },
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

/// Öğrenilmiş tablo bu kadar saniyede bir yeniden hesaplanır.
const LEARN_REFRESH_SECS: i64 = 600;

/// Döngünün turlar arasında taşıdığı durum.
#[derive(Default)]
struct LoopState {
    /// Günlük işler (yedek, öğrenme) bugün yapıldı mı.
    daily_for: Option<chrono::NaiveDate>,
    learned: Option<(i64, Learned)>,
}

/// Güncel öğrenilmiş tablo; ayar kapalıysa None.
fn refresh_learned<'a>(
    cache: &'a mut Option<(i64, Learned)>,
    db: &Connection,
    prof: &DayProfile,
    enabled: bool,
    now: i64,
) -> Option<&'a Learned> {
    if !enabled {
        *cache = None;
        return None;
    }
    if cache
        .as_ref()
        .is_none_or(|(at, _)| now - at >= LEARN_REFRESH_SECS)
    {
        *cache = learn::learned(db, &SystemClock, prof, now)
            .ok()
            .map(|l| (now, l));
    }
    cache.as_ref().map(|(_, l)| l)
}

fn scheduler_step(
    app: &AppHandle,
    signals: &mut WindowsSignals,
    loop_state: &mut LoopState,
) -> Duration {
    let state = app.state::<AppState>();
    let now = now_unix();
    let now_l = now_local();
    let (prof, settings, cands, dues, idle, review, session, ritual) = {
        let db = lock(&state.db);
        let Ok(Some(prof)) = profile::get_profile(&db) else {
            return Duration::from_secs(IDLE_POLL_SECS.unsigned_abs());
        };
        let settings = profile::get_settings(&db).unwrap_or_default();
        let learned = refresh_learned(
            &mut loop_state.learned,
            &db,
            &prof,
            settings.learn_hours,
            now,
        );
        let cands = candidates(&db, Some(&prof), learned).unwrap_or_default();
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
        quiet_until: availability::current(&settings).until,
        focus: session.as_ref().map(|s| FocusTick {
            id: s.id.clone(),
            over: s.is_over(now),
        }),
        ritual,
        welcome: settings.welcome_summary,
    };
    let snap = signals.snapshot();
    if session.as_ref().is_some_and(|s| s.pause_expired(now)) {
        let _ = focus_rt::finish(app, "stopped");
        return PENDING_POLL;
    }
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
            *lock(&state.review_practice) = false;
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
    // Kimse yokken hızlı yoklamaya gerek yok; dönüş en geç 30 sn içinde fark edilir.
    let here = snap.mode != SystemMode::Locked && snap.idle_secs < AWAY_SECS;
    if here && (pending || !dues.is_empty() || asking || ctx.ritual.is_some()) {
        PENDING_POLL
    } else {
        idle
    }
}

/// Günde bir kez: otomatik yedek ve öğrenilmiş zirvenin yenilenmesi. Hata olursa (disk dolu vb.) sessizce
/// geçilir, ertesi gün yeniden denenir.
fn daily(app: &AppHandle, st: &mut LoopState) {
    let now = now_local();
    if st.daily_for == Some(now.date()) {
        return;
    }
    st.daily_for = Some(now.date());
    let state = app.state::<AppState>();
    let dir = state.data_dir.join(backup::DIR);
    let (made, shifted) = {
        let db = lock(&state.db);
        let made = backup::create_auto_if_needed(&db, &dir, now);
        let enabled = profile::get_settings(&db).unwrap_or_default().learn_hours;
        let shifted = match profile::get_profile(&db) {
            Ok(Some(p)) => learn::refresh_shift(&db, &SystemClock, &p, enabled, now_unix()),
            _ => Ok(false),
        };
        (made, shifted)
    };
    if matches!(made, Ok(Some(_))) {
        let _ = app.emit(crate::commands::backup::EV_BACKUPS_CHANGED, ());
    }
    if matches!(shifted, Ok(true)) {
        let _ = app.emit(EV_SETTINGS_CHANGED, ());
    }
}

pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_TICK_DELAY).await;
        let mut signals = WindowsSignals::new();
        let mut loop_state = LoopState::default();
        loop {
            daily(&app, &mut loop_state);
            let delay = scheduler_step(&app, &mut signals, &mut loop_state);
            tokio::time::sleep(delay).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::domain::{Difficulty, NewTask};

    #[test]
    fn work_set_aside_for_tomorrow_is_left_alone_today() {
        let c = db::open_in_memory().unwrap();
        let mk = |due_at| {
            tasks::create(
                &c,
                NewTask {
                    title: "iş".into(),
                    difficulty: Difficulty::Easy,
                    due_at,
                },
                1000,
            )
            .unwrap()
        };
        let mut t = mk(None);
        assert!(!set_aside(&t, "2026-11-29", Some(5000)));
        t.picked_day = Some("2026-11-29".into());
        assert!(!set_aside(&t, "2026-11-29", Some(5000)));
        t.picked_day = Some("2026-11-30".into());
        assert!(set_aside(&t, "2026-11-29", Some(5000)));
        assert!(!set_aside(&t, "2026-11-30", Some(90_000)));
        // Geçmiş gün için seçilmişse normal iş gibi
        t.picked_day = Some("2026-11-28".into());
        assert!(!set_aside(&t, "2026-11-29", Some(5000)));
        // Son tarihi bugünse hatırlatılır
        let mut due = mk(Some(4000));
        due.picked_day = Some("2026-11-30".into());
        assert!(!set_aside(&due, "2026-11-29", Some(5000)));
    }
}
