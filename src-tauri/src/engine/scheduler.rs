//! Saf zamanlayıcı durum makinesi: hangi görev, ne zaman, aynı anda en fazla bir pop-up.

use chrono::NaiveDateTime;

use crate::domain::Intensity;
use crate::engine::daymap::Window;
use crate::engine::delivery::{Delivery, Signals, decide};
use crate::engine::score::{Candidate, hours_to_due, min_gap_min, pick_task};

#[derive(Clone, Debug)]
pub struct TickCtx {
    pub now_unix: i64,
    pub now_local: NaiveDateTime,
    pub window: Window,
    pub intensity: Intensity,
    pub quiet_until: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowRequest {
    pub task_id: String,
}

#[derive(Clone, Debug)]
struct Pending {
    task_id: String,
    since: i64,
}

#[derive(Default, Debug)]
pub struct SchedulerCore {
    pending: Option<Pending>,
    showing: Option<String>,
    showing_since: Option<i64>,
    last_closed: Option<i64>,
}

/// Pop-up penceresi bu kadar süre yoksa "gösteriliyor" durumu bırakılır (pencere oluşturulamadı / kapatıldı).
const STALE_SHOWING_SECS: i64 = 30;

impl SchedulerCore {
    pub fn is_showing(&self) -> bool {
        self.showing.is_some()
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn showing_task(&self) -> Option<&str> {
        self.showing.as_deref()
    }

    pub fn on_closed(&mut self, now_unix: i64) {
        self.showing = None;
        self.showing_since = None;
        self.pending = None;
        self.last_closed = Some(now_unix);
    }

    /// Geliştirici tetikleyicisi: kuralları atlayıp hemen göster.
    pub fn force(&mut self, task_id: String, now_unix: i64) -> ShowRequest {
        self.pending = None;
        self.showing = Some(task_id.clone());
        self.showing_since = Some(now_unix);
        ShowRequest { task_id }
    }

    /// Gözcü: pop-up "gösteriliyor" sayılırken penceresi yoksa ve en az 30 sn geçtiyse durumu kapatır.
    pub fn release_if_stale(&mut self, now_unix: i64, window_alive: bool) -> bool {
        let stale = !window_alive && self.showing_since.is_some_and(|s| now_unix - s >= STALE_SHOWING_SECS);
        if stale {
            self.on_closed(now_unix);
        }
        stale
    }

    pub fn tick(&mut self, ctx: &TickCtx, cands: &[Candidate], s: &Signals) -> Option<ShowRequest> {
        if self.showing.is_some() {
            return None;
        }
        if ctx.window == Window::Quiet || ctx.quiet_until.is_some_and(|q| q > ctx.now_unix) {
            self.pending = None;
            return None;
        }
        if let Some(p) = &self.pending
            && !cands.iter().any(|c| c.task.id == p.task_id) {
                self.pending = None;
                return None;
            }
        if self.pending.is_none() {
            let id = pick_task(cands, ctx.window, ctx.now_unix, ctx.intensity)?;
            let task = &cands.iter().find(|c| c.task.id == id)?.task;
            let gap_secs = min_gap_min(ctx.intensity, hours_to_due(task, ctx.now_unix)) * 60;
            if self.last_closed.is_some_and(|l| ctx.now_unix - l < gap_secs) {
                return None;
            }
            self.pending = Some(Pending { task_id: id, since: ctx.now_unix });
        }
        let p = self.pending.as_ref()?;
        let waited = u64::try_from(ctx.now_unix - p.since).unwrap_or(0);
        match decide(s, waited) {
            Delivery::ShowNow => {
                let p = self.pending.take()?;
                self.showing = Some(p.task_id.clone());
                self.showing_since = Some(ctx.now_unix);
                Some(ShowRequest { task_id: p.task_id })
            }
            Delivery::Wait | Delivery::Hold | Delivery::Away => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Difficulty, Intensity, Task, TaskStatus};
    use crate::engine::daymap::Window;
    use crate::engine::delivery::{Signals, SystemMode};
    use crate::engine::score::Candidate;
    use chrono::DateTime;

    const T: i64 = 1_764_000_000;

    fn cand(id: &str) -> Candidate {
        Candidate {
            task: Task {
                id: id.into(),
                title: id.into(),
                difficulty: Difficulty::Easy,
                due_at: None,
                first_step: None,
                why: None,
                when_where: None,
                status: TaskStatus::Open,
                snooze_count: 0,
                snoozed_until: None,
                started_at: None,
                parent_id: None,
                created_at: T - 3600,
                updated_at: T - 3600,
                completed_at: None,
            },
            shown_today: 0,
        }
    }

    fn ctx(now: i64, window: Window) -> TickCtx {
        TickCtx {
            now_unix: now,
            now_local: DateTime::from_timestamp(now, 0).unwrap().naive_utc(),
            window,
            intensity: Intensity::Insistent,
            quiet_until: None,
        }
    }

    const SHOW: Signals = Signals { idle_secs: 30, fg_changed_secs_ago: None, mode: SystemMode::Normal };
    const TYPING: Signals = Signals { idle_secs: 1, fg_changed_secs_ago: Some(300), mode: SystemMode::Normal };

    #[test]
    fn respects_min_gap() {
        let mut core = SchedulerCore::default();
        core.on_closed(T);
        assert_eq!(core.tick(&ctx(T + 10 * 60, Window::Dip), &[cand("a")], &SHOW), None);
        assert_eq!(core.tick(&ctx(T + 26 * 60, Window::Dip), &[cand("a")], &SHOW), Some(ShowRequest { task_id: "a".into() }));
    }

    #[test]
    fn one_popup_at_a_time() {
        let mut core = SchedulerCore::default();
        assert!(core.tick(&ctx(T, Window::Dip), &[cand("a"), cand("b")], &SHOW).is_some());
        assert!(core.is_showing());
        assert_eq!(core.tick(&ctx(T + 3600, Window::Dip), &[cand("a"), cand("b")], &SHOW), None);
    }

    #[test]
    fn resume_after_long_sleep_shows_single_popup() {
        let mut core = SchedulerCore::default();
        core.on_closed(T);
        let cands: Vec<_> = ["a", "b", "c", "d", "e"].into_iter().map(cand).collect();
        let later = T + 8 * 3600;
        assert!(core.tick(&ctx(later, Window::Dip), &cands, &SHOW).is_some());
        assert_eq!(core.tick(&ctx(later + 5, Window::Dip), &cands, &SHOW), None);
    }

    #[test]
    fn waits_for_breakpoint_then_shows() {
        let mut core = SchedulerCore::default();
        assert_eq!(core.tick(&ctx(T, Window::Dip), &[cand("a")], &TYPING), None);
        assert!(core.is_pending());
        assert_eq!(core.tick(&ctx(T + 600, Window::Dip), &[cand("a")], &TYPING), Some(ShowRequest { task_id: "a".into() }));
    }

    #[test]
    fn pending_dropped_when_task_disappears() {
        let mut core = SchedulerCore::default();
        assert_eq!(core.tick(&ctx(T, Window::Dip), &[cand("a")], &TYPING), None);
        assert!(core.is_pending());
        assert_eq!(core.tick(&ctx(T + 5, Window::Dip), &[], &TYPING), None);
        assert!(!core.is_pending());
    }

    #[test]
    fn quiet_window_and_quiet_until_never_show() {
        let mut core = SchedulerCore::default();
        assert_eq!(core.tick(&ctx(T, Window::Quiet), &[cand("a")], &SHOW), None);
        let mut c = ctx(T, Window::Dip);
        c.quiet_until = Some(T + 60);
        assert_eq!(core.tick(&c, &[cand("a")], &SHOW), None);
    }

    #[test]
    fn stale_showing_released_only_when_window_missing_long_enough() {
        let mut core = SchedulerCore::default();
        assert!(core.tick(&ctx(T, Window::Dip), &[cand("a")], &SHOW).is_some());
        assert!(!core.release_if_stale(T + 10, false));
        assert!(!core.release_if_stale(T + 600, true));
        assert!(core.is_showing());
        assert!(core.release_if_stale(T + 31, false));
        assert!(!core.is_showing());
        assert!(core.tick(&ctx(T + 31 + 26 * 60, Window::Dip), &[cand("a")], &SHOW).is_some());
    }

    #[test]
    fn force_shows_immediately_and_close_resets() {
        let mut core = SchedulerCore::default();
        assert_eq!(core.force("x".into(), T), ShowRequest { task_id: "x".into() });
        assert!(core.is_showing());
        core.on_closed(T);
        assert!(!core.is_showing());
    }
}
