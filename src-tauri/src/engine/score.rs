//! Hangi görevin ne zaman hatırlatılacağı: Zamansal Motivasyon Teorisi'nden esinlenen skor + sıklık kuralları.

use crate::domain::{Difficulty, Intensity, Task};
use crate::engine::daymap::Window;

const URGENCY_K: f64 = 0.1;
const UNDATED_URGENCY: f64 = 0.15;
const MIN_SCORE: f64 = 0.05;
const STARTED_QUIET_SECS: i64 = 90 * 60;
const DUE_SOON_HOURS: f64 = 24.0;

#[derive(Clone, Debug)]
pub struct Candidate {
    pub task: Task,
    pub shown_today: u32,
    /// Bugünün en önemli işlerindense günün bitişi (unix): o an son tarih gibi sayılır.
    pub day_end: Option<i64>,
    /// Bu saatte bu zorlukta işe başlama eğilimi (1 = normal): sıralamayı ve sıklığı etkiler, işi susturmaz.
    pub learned: f64,
}

/// 1/(1 + k·saat). Süresi geçmişse 1.0, tarihsizse 0.15.
pub fn urgency(hours_to_due: Option<f64>) -> f64 {
    match hours_to_due {
        None => UNDATED_URGENCY,
        Some(h) if h <= 0.0 => 1.0,
        Some(h) => 1.0 / (1.0 + URGENCY_K * h),
    }
}

/// Pencere ile görev zorluğunun uyumu. Son tarihe 24 sa'ten az kalmış zor işler her pencerede (Sessiz hariç) en az 0.7 alır.
pub fn fit(window: Window, d: Difficulty, hours_to_due: Option<f64>) -> f64 {
    let base: f64 = match (window, d) {
        (Window::Peak, Difficulty::Easy) => 0.6,
        (Window::Peak, Difficulty::Medium) => 0.9,
        (Window::Peak, Difficulty::Hard) => 1.0,
        (Window::Neutral, Difficulty::Easy) => 0.8,
        (Window::Neutral, Difficulty::Medium) => 0.9,
        (Window::Neutral, Difficulty::Hard) => 0.5,
        (Window::WarmUp, Difficulty::Easy) => 1.0,
        (Window::WarmUp, Difficulty::Medium) => 0.6,
        (Window::WarmUp, Difficulty::Hard) => 0.2,
        (Window::Dip, Difficulty::Easy) => 1.0,
        (Window::Dip, Difficulty::Medium) => 0.5,
        (Window::Dip, Difficulty::Hard) => 0.0,
        (Window::SecondWind, Difficulty::Easy) => 0.8,
        (Window::SecondWind, Difficulty::Medium) => 1.0,
        (Window::SecondWind, Difficulty::Hard) => 0.6,
        (Window::WindDown, Difficulty::Easy) => 0.8,
        (Window::WindDown, Difficulty::Medium) => 0.3,
        (Window::WindDown, Difficulty::Hard) => 0.0,
        (Window::Quiet, _) => 0.0,
    };
    let due_soon = hours_to_due.is_some_and(|h| h < DUE_SOON_HOURS);
    if window != Window::Quiet && d == Difficulty::Hard && due_soon {
        base.max(0.7)
    } else {
        base
    }
}

/// Uzun süredir bekleyen işlere küçük bir öncelik (en fazla bir hafta).
pub fn neglect_bonus(age_days: f64) -> f64 {
    1.0 + age_days.clamp(0.0, 7.0) * 0.05
}

pub fn min_gap_min(i: Intensity, hours_to_due: Option<f64>) -> i64 {
    match i {
        Intensity::Insistent if hours_to_due.is_some_and(|h| h < DUE_SOON_HOURS) => 20,
        Intensity::Insistent => 25,
        Intensity::Balanced => 45,
        Intensity::Calm => 90,
    }
}

pub fn daily_cap_undated(i: Intensity) -> u32 {
    match i {
        Intensity::Insistent => 3,
        Intensity::Balanced => 2,
        Intensity::Calm => 1,
    }
}

pub fn hours_to_due(t: &Task, now: i64) -> Option<f64> {
    t.due_at.map(|d| (d - now) as f64 / 3600.0)
}

/// Günün en önemli işleri, diğer tarihsiz işlerden günde bu kadar fazla hatırlatılabilir.
const PICKED_EXTRA: u32 = 2;

fn eligible(c: &Candidate, now: i64, i: Intensity) -> bool {
    let t = &c.task;
    let recently_started = t.started_at.is_some_and(|s| now - s < STARTED_QUIET_SECS);
    let snoozed = t.snoozed_until.is_some_and(|u| u > now);
    let cap = daily_cap_undated(i) + if c.day_end.is_some() { PICKED_EXTRA } else { 0 };
    let capped = t.due_at.is_none() && c.shown_today >= cap;
    !recently_started && !snoozed && !capped
}

fn score(c: &Candidate, window: Window, now: i64) -> f64 {
    let t = &c.task;
    let own = hours_to_due(t, now);
    // Seçilmiş iş bugün bitsin isteniyor: günün sonu da bir son tarihtir.
    let h = match (own, c.day_end) {
        (Some(a), Some(e)) => Some(a.min((e - now) as f64 / 3600.0)),
        (None, Some(e)) => Some((e - now) as f64 / 3600.0),
        (own, None) => own,
    };
    let age_days = (now - t.created_at) as f64 / 86_400.0;
    urgency(h) * fit(window, t.difficulty, h) * neglect_bonus(age_days)
}

/// En yüksek skorlu uygun görevin id'si; eşitlikte daha eski görev kazanır.
pub fn pick_task(cands: &[Candidate], window: Window, now: i64, i: Intensity) -> Option<String> {
    cands
        .iter()
        .filter(|c| eligible(c, now, i))
        .map(|c| (score(c, window, now), c))
        .filter(|(s, _)| *s > MIN_SCORE)
        .map(|(s, c)| (s * c.learned, &c.task))
        .max_by(|(sa, ta), (sb, tb)| sa.total_cmp(sb).then(tb.created_at.cmp(&ta.created_at)))
        .map(|(_, t)| t.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Difficulty, Intensity, Task, TaskStatus};
    use crate::engine::daymap::Window;

    const NOW: i64 = 1_764_000_000;

    fn task(id: &str, d: Difficulty) -> Task {
        Task {
            id: id.into(),
            title: id.into(),
            difficulty: d,
            due_at: None,
            first_step: None,
            why: None,
            when_where: None,
            status: TaskStatus::Open,
            snooze_count: 0,
            snoozed_until: None,
            started_at: None,
            parent_id: None,
            created_at: NOW - 3600,
            updated_at: NOW - 3600,
            completed_at: None,
            picked_day: None,
            picked_rank: None,
            worked_min: 0,
        }
    }

    fn c(t: Task) -> Candidate {
        Candidate {
            task: t,
            shown_today: 0,
            day_end: None,
            learned: 1.0,
        }
    }

    #[test]
    fn urgency_rises_as_deadline_nears() {
        assert!(urgency(Some(1.0)) > urgency(Some(10.0)));
        assert!((urgency(Some(10.0)) - 0.5).abs() < 1e-9);
        assert_eq!(urgency(Some(-5.0)), 1.0);
        assert_eq!(urgency(Some(0.0)), 1.0);
        assert!((urgency(None) - 0.15).abs() < 1e-9);
    }

    #[test]
    fn hard_task_blocked_in_dip_unless_due_soon() {
        assert_eq!(fit(Window::Dip, Difficulty::Hard, Some(48.0)), 0.0);
        assert_eq!(fit(Window::Dip, Difficulty::Hard, Some(10.0)), 0.7);
        assert_eq!(fit(Window::Peak, Difficulty::Hard, Some(10.0)), 1.0);
        assert_eq!(fit(Window::Quiet, Difficulty::Easy, Some(1.0)), 0.0);
        assert_eq!(fit(Window::Quiet, Difficulty::Hard, Some(1.0)), 0.0);
    }

    #[test]
    fn neglect_bonus_caps_at_a_week() {
        assert_eq!(neglect_bonus(0.0), 1.0);
        assert!((neglect_bonus(7.0) - 1.35).abs() < 1e-9);
        assert!((neglect_bonus(30.0) - 1.35).abs() < 1e-9);
    }

    #[test]
    fn pick_prefers_hard_in_peak_easy_in_dip() {
        let cands = [
            c(task("kolay", Difficulty::Easy)),
            c(task("zor", Difficulty::Hard)),
        ];
        assert_eq!(
            pick_task(&cands, Window::Peak, NOW, Intensity::Insistent).as_deref(),
            Some("zor")
        );
        assert_eq!(
            pick_task(&cands, Window::Dip, NOW, Intensity::Insistent).as_deref(),
            Some("kolay")
        );
    }

    #[test]
    fn pick_prefers_nearer_deadline() {
        let mut a = task("uzak", Difficulty::Medium);
        a.due_at = Some(NOW + 72 * 3600);
        let mut b = task("yakin", Difficulty::Medium);
        b.due_at = Some(NOW + 2 * 3600);
        assert_eq!(
            pick_task(&[c(a), c(b)], Window::Neutral, NOW, Intensity::Insistent).as_deref(),
            Some("yakin")
        );
    }

    #[test]
    fn pick_skips_started_snoozed_and_capped() {
        let mut started = task("basladi", Difficulty::Easy);
        started.started_at = Some(NOW - 30 * 60);
        let mut snoozed = task("ertelendi", Difficulty::Easy);
        snoozed.snoozed_until = Some(NOW + 600);
        let capped = Candidate {
            task: task("doldu", Difficulty::Easy),
            shown_today: 3,
            day_end: None,
            learned: 1.0,
        };
        assert_eq!(
            pick_task(
                &[c(started), c(snoozed), capped],
                Window::Dip,
                NOW,
                Intensity::Insistent
            ),
            None
        );
    }

    #[test]
    fn started_long_ago_and_expired_snooze_are_eligible() {
        let mut started = task("eski", Difficulty::Easy);
        started.started_at = Some(NOW - 91 * 60);
        started.snoozed_until = Some(NOW - 1);
        assert_eq!(
            pick_task(&[c(started)], Window::Dip, NOW, Intensity::Insistent).as_deref(),
            Some("eski")
        );
    }

    #[test]
    fn cadence_values() {
        assert_eq!(min_gap_min(Intensity::Insistent, None), 25);
        assert_eq!(min_gap_min(Intensity::Insistent, Some(48.0)), 25);
        assert_eq!(min_gap_min(Intensity::Insistent, Some(10.0)), 20);
        assert_eq!(min_gap_min(Intensity::Balanced, Some(10.0)), 45);
        assert_eq!(min_gap_min(Intensity::Calm, None), 90);
        assert_eq!(daily_cap_undated(Intensity::Insistent), 3);
        assert_eq!(daily_cap_undated(Intensity::Balanced), 2);
        assert_eq!(daily_cap_undated(Intensity::Calm), 1);
    }

    #[test]
    fn picked_for_today_comes_before_other_undated_tasks() {
        let mut cands = vec![
            c(task("eski", Difficulty::Easy)),
            c(task("secili", Difficulty::Easy)),
        ];
        cands[0].task.created_at = NOW - 6 * 86_400;
        assert_eq!(
            pick_task(&cands, Window::WarmUp, NOW, Intensity::Insistent).as_deref(),
            Some("eski")
        );
        cands[1].day_end = Some(NOW + 8 * 3600);
        assert_eq!(
            pick_task(&cands, Window::WarmUp, NOW, Intensity::Insistent).as_deref(),
            Some("secili")
        );
    }

    #[test]
    fn picked_tasks_may_be_shown_a_bit_more_often() {
        let mut k = c(task("secili", Difficulty::Easy));
        k.shown_today = 3;
        assert_eq!(
            pick_task(&[k.clone()], Window::WarmUp, NOW, Intensity::Insistent),
            None
        );
        k.day_end = Some(NOW + 8 * 3600);
        assert!(pick_task(&[k.clone()], Window::WarmUp, NOW, Intensity::Insistent).is_some());
        k.shown_today = 5;
        assert_eq!(
            pick_task(&[k], Window::WarmUp, NOW, Intensity::Insistent),
            None
        );
    }

    #[test]
    fn learned_hours_change_the_order_but_never_silence_a_task() {
        let mut cands = vec![
            c(task("eski", Difficulty::Easy)),
            c(task("yeni", Difficulty::Medium)),
        ];
        cands[0].task.created_at = NOW - 3 * 86_400;
        assert_eq!(
            pick_task(&cands, Window::Dip, NOW, Intensity::Insistent).as_deref(),
            Some("eski")
        );
        cands[0].learned = 0.6;
        cands[1].learned = 1.5;
        cands[1].task.due_at = Some(NOW + 60 * 3600);
        assert_eq!(
            pick_task(&cands, Window::Dip, NOW, Intensity::Insistent).as_deref(),
            Some("yeni")
        );
        // Tek iş kaldıysa kötü saatte de gösterilebilir (sadece daha seyrek)
        let mut only = c(task("tek", Difficulty::Easy));
        only.learned = 0.6;
        assert!(pick_task(&[only], Window::WindDown, NOW, Intensity::Insistent).is_some());
    }
}
