//! Saf zamanlayıcı durum makinesi: hatırlatıcılar ve görevler, aynı anda en fazla bir pop-up.

use chrono::NaiveDateTime;

use crate::domain::Intensity;
use crate::engine::daymap::Window;
use crate::engine::delivery::{
    AWAY_SECS, Delivery, Signals, SystemMode, TYPING_PAUSE_SECS, decide,
};
use crate::engine::score::{Candidate, hours_to_due, min_gap_min, pick_task};

#[derive(Clone, Debug)]
pub struct TickCtx {
    pub now_unix: i64,
    pub now_local: NaiveDateTime,
    pub window: Window,
    pub intensity: Intensity,
    pub quiet_until: Option<i64>,
    /// Etkin odak oturumu: sürerken sadece tam saatli hatırlatıcılar gelir.
    pub focus: Option<FocusTick>,
    /// Bugün sorulması gereken sabah planı / akşam kapanışı.
    pub ritual: Option<Ritual>,
    /// Dönüşte birikenler tek kartta toplansın mı.
    pub welcome: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusTick {
    pub id: String,
    /// Süre doldu: "Nasıl gitti?" sorulmalı.
    pub over: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ritual {
    Morning,
    Evening,
}

/// Pop-up'ta gösterilen şey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Task(String),
    Reminder(String),
    /// Ezber tekrar oturumu (içerik gösterim anında seçilir).
    Review,
    /// Az önce "Unuttum" denen kartların kısa tekrarı.
    Relearn,
    /// Odak (ya da mola) süresi doldu.
    FocusEnd(String),
    Morning,
    Evening,
    /// Uzaktayken birikenlerin özeti.
    Welcome,
}

/// Tekrar için hazır kartlar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReviewDue {
    /// Vadesi gelmiş + günlük sınır dahilindeki yeni kartlar.
    pub cards_ready: u32,
    /// Bunların içinde az önce unutulup kısa arası dolmuş olanlar.
    pub relearn_ready: u32,
    /// Sınavı yakın (≤7 gün) kategorilerde hazır olanlar.
    pub exam_ready: u32,
}

/// İki tekrar oturumu arasında en az bu kadar süre olur.
pub const REVIEW_GAP_SECS: i64 = 75 * 60;
/// Unutulan kartların kısa tekrarı, son oturumdan en az bu kadar sonra gelir.
pub const RELEARN_GAP_SECS: i64 = 10 * 60;
/// Sınavı yakın kategorilerde bu kadar kart hazırsa oturumlar sıklaşır.
const EXAM_BACKLOG: u32 = 5;
/// Sabah/akşam sorusu, başka bir pop-up kapandıktan en az bu kadar sonra gelir.
const RITUAL_GAP_SECS: i64 = 5 * 60;
/// Odak sorusu cevapsız kapatılırsa bu kadar sonra yeniden sorulur.
const FOCUS_REASK_SECS: i64 = 5 * 60;
/// Odak sorusu ve hoş geldin özeti, yazmanın bitmesini en fazla bu kadar bekler.
const GENTLE_WAIT_SECS: i64 = 120;
/// Israrcı modda bu kadar kart birikmişse pencere fark etmeksizin oturum açılır (Sessiz hariç).
const REVIEW_BACKLOG: u32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShowRequest {
    Show(Item),
    /// Tam ekran/sunum sırasında tam saatli hatırlatıcı: pop-up yerine köşe bildirimi.
    Toast(String),
}

/// Zamanı gelmiş bir hatırlatıcı. `exact`: tam saatinde; değilse `flex_secs` kadar uygun an kollanır.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReminderDue {
    pub id: String,
    pub fire_at: i64,
    pub exact: bool,
    pub flex_secs: u64,
}

#[derive(Clone, Debug)]
struct Pending {
    task_id: String,
    since: i64,
}

#[derive(Default, Debug)]
pub struct SchedulerCore {
    pending: Option<Pending>,
    showing: Option<Item>,
    showing_since: Option<i64>,
    /// Sadece görev pop-up'ları kapanınca güncellenir; hatırlatıcılar görev aralığını sıfırlamaz.
    last_closed: Option<i64>,
    /// Son tekrar oturumunun kapandığı an.
    last_review_closed: Option<i64>,
    last_relearn_closed: Option<i64>,
    /// Son normal oturumdan beri kaç kısa tekrar yapıldı (bıktırmamak için sınırlı).
    relearn_streak: u8,
    /// Herhangi bir pop-up'ın kapandığı son an.
    last_any_closed: Option<i64>,
    focus_over_since: Option<i64>,
    /// (oturum, şu andan önce sorma)
    focus_ask_after: Option<(String, i64)>,
    /// Kullanıcı bilgisayar başında mı (açılışta henüz bilinmiyor → ilk tur "dönüş" sayılır).
    present: bool,
    /// Dönüş anı: biriken öğeler tek kartta gösterilmeyi bekliyor olabilir.
    welcome_since: Option<i64>,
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

    pub fn showing_item(&self) -> Option<&Item> {
        self.showing.as_ref()
    }

    pub fn on_closed(&mut self, now_unix: i64) {
        if self.showing.is_some() {
            self.last_any_closed = Some(now_unix);
        }
        match self.showing.take() {
            Some(Item::Task(_)) => {
                self.last_closed = Some(now_unix);
                self.pending = None;
            }
            Some(Item::Review) => {
                self.last_review_closed = Some(now_unix);
                self.relearn_streak = 0;
            }
            Some(Item::Relearn) => {
                self.last_relearn_closed = Some(now_unix);
                self.relearn_streak = self.relearn_streak.saturating_add(1);
            }
            Some(Item::FocusEnd(id)) => {
                self.focus_ask_after = Some((id, now_unix + FOCUS_REASK_SECS));
                self.last_closed = Some(now_unix);
            }
            // Bunlardan hemen sonra bir de görev pop-up'ı gelmesin.
            Some(Item::Morning | Item::Evening | Item::Welcome) => {
                self.last_closed = Some(now_unix);
            }
            Some(Item::Reminder(_)) | None => {}
        }
        self.showing_since = None;
    }

    /// Geliştirici tetikleyicisi: kuralları atlayıp hemen göster.
    pub fn force(&mut self, item: Item, now_unix: i64) -> ShowRequest {
        if matches!(item, Item::Task(_)) {
            self.pending = None;
        }
        self.showing = Some(item.clone());
        self.showing_since = Some(now_unix);
        ShowRequest::Show(item)
    }

    /// Gözcü: pop-up "gösteriliyor" sayılırken penceresi yoksa ve en az 30 sn geçtiyse durumu kapatır.
    pub fn release_if_stale(&mut self, now_unix: i64, window_alive: bool) -> bool {
        let stale = !window_alive
            && self
                .showing_since
                .is_some_and(|s| now_unix - s >= STALE_SHOWING_SECS);
        if stale {
            self.on_closed(now_unix);
        }
        stale
    }

    fn show(&mut self, item: Item, now_unix: i64) -> Option<ShowRequest> {
        self.showing = Some(item.clone());
        self.showing_since = Some(now_unix);
        Some(ShowRequest::Show(item))
    }

    /// Hatırlatıcı kararı. `Some(r)` → karar verildi (gösterim/bildirim ya da bekle); `None` → hatırlatıcı yok, görevlere geç.
    fn tick_reminders(
        &mut self,
        ctx: &TickCtx,
        reminders: &[ReminderDue],
        s: &Signals,
    ) -> Option<Option<ShowRequest>> {
        // Kullanıcının açtığı "1 saat sessiz" / "Bugünlük dur" her şeyi susturur (tam saatliler dahil);
        // kaçanlar sessizlik bitince gösterilir. Uyku penceresi ise sadece esnekleri susturur.
        if ctx.quiet_until.is_some_and(|q| q > ctx.now_unix) {
            return None;
        }
        let quiet = ctx.window == Window::Quiet;
        let earliest = |exact: bool| {
            reminders
                .iter()
                .filter(|r| r.exact == exact && (exact || !quiet))
                .min_by_key(|r| r.fire_at)
        };
        // Tam saatliler önce: uygun anı bekleyen esnek bir hatırlatıcı ilacı geciktirmesin.
        let r = earliest(true).or_else(|| earliest(false))?;
        let waited = u64::try_from(ctx.now_unix - r.fire_at).unwrap_or(0);
        let away = s.mode == SystemMode::Locked || s.idle_secs >= AWAY_SECS;
        if !r.exact && waited < r.flex_secs {
            // Esneklik süresi dolana kadar sadece kırılma noktasında göster (decide'ın 10 dk sınırı burada geçerli değil).
            return Some(match decide(s, 0) {
                Delivery::ShowNow => self.show(Item::Reminder(r.id.clone()), ctx.now_unix),
                _ => None,
            });
        }
        Some(if away {
            None
        } else if matches!(s.mode, SystemMode::Fullscreen | SystemMode::Presentation) {
            Some(ShowRequest::Toast(r.id.clone()))
        } else {
            self.show(Item::Reminder(r.id.clone()), ctx.now_unix)
        })
    }

    pub fn tick(
        &mut self,
        ctx: &TickCtx,
        reminders: &[ReminderDue],
        cands: &[Candidate],
        s: &Signals,
    ) -> Option<ShowRequest> {
        self.tick_with_review(ctx, reminders, None, cands, s)
    }

    fn is_away(s: &Signals) -> bool {
        s.mode == SystemMode::Locked || s.idle_secs >= AWAY_SECS
    }

    /// Kullanıcının gidip gelmesini izler. Uzakta, kilitli ya da "sessiz"den dönüş bir kez işaretlenir.
    fn track_presence(&mut self, ctx: &TickCtx, s: &Signals) {
        let muted = ctx.quiet_until.is_some_and(|q| q > ctx.now_unix);
        if Self::is_away(s) || muted {
            self.present = false;
            self.welcome_since = None;
        } else if !self.present {
            self.present = true;
            self.welcome_since = Some(ctx.now_unix);
        }
    }

    /// Dönüşte birikenler: en az 2 hatırlatıcı ya da 1 hatırlatıcı + görev/kart varsa tek kartta özet.
    /// `Some(r)` → karar verildi (göster ya da biraz bekle); `None` → özet gerekmiyor, normal akış.
    fn tick_welcome(
        &mut self,
        ctx: &TickCtx,
        reminders: &[ReminderDue],
        review: Option<&ReviewDue>,
        cands: &[Candidate],
        s: &Signals,
    ) -> Option<Option<ShowRequest>> {
        let since = self.welcome_since?;
        if !ctx.welcome || s.mode != SystemMode::Normal {
            return None;
        }
        let quiet = ctx.window == Window::Quiet;
        let due = reminders.iter().filter(|r| r.exact || !quiet).count();
        let extra = !quiet
            && (self.review_in_order(ctx, review)
                || pick_task(cands, ctx.window, ctx.now_unix, ctx.intensity).is_some());
        if due < 2 && !(due == 1 && extra) {
            self.welcome_since = None;
            return None;
        }
        if s.idle_secs >= TYPING_PAUSE_SECS || ctx.now_unix - since >= GENTLE_WAIT_SECS {
            self.welcome_since = None;
            return Some(self.show(Item::Welcome, ctx.now_unix));
        }
        Some(None)
    }

    /// Odak sürerken: sadece tam saatli hatırlatıcılar; süre dolunca nazikçe "Nasıl gitti?".
    fn tick_focus(
        &mut self,
        ctx: &TickCtx,
        f: &FocusTick,
        reminders: &[ReminderDue],
        s: &Signals,
    ) -> Option<ShowRequest> {
        self.pending = None;
        self.welcome_since = None;
        let exact: Vec<ReminderDue> = reminders.iter().filter(|r| r.exact).cloned().collect();
        if let Some(Some(req)) = self.tick_reminders(ctx, &exact, s) {
            return Some(req);
        }
        if !f.over {
            self.focus_over_since = None;
            return None;
        }
        let since = *self.focus_over_since.get_or_insert(ctx.now_unix);
        let postponed = self
            .focus_ask_after
            .as_ref()
            .is_some_and(|(id, t)| *id == f.id && ctx.now_unix < *t);
        let screen_free = !matches!(s.mode, SystemMode::Fullscreen | SystemMode::Presentation);
        let calm = s.idle_secs >= TYPING_PAUSE_SECS || ctx.now_unix - since >= GENTLE_WAIT_SECS;
        // Müsait değilken soru da gelmez (hap süreyi göstermeye devam eder).
        let muted = ctx.quiet_until.is_some_and(|q| q > ctx.now_unix);
        if muted || postponed || Self::is_away(s) || !screen_free || !calm {
            return None;
        }
        self.show(Item::FocusEnd(f.id.clone()), ctx.now_unix)
    }

    fn ritual_ready(&self, ctx: &TickCtx, s: &Signals) -> Option<Item> {
        let gap_ok = self
            .last_any_closed
            .is_none_or(|l| ctx.now_unix - l >= RITUAL_GAP_SECS);
        if !gap_ok || decide(s, 0) != Delivery::ShowNow {
            return None;
        }
        ctx.ritual.map(|r| match r {
            Ritual::Morning => Item::Morning,
            Ritual::Evening => Item::Evening,
        })
    }

    /// Tekrar oturumu: kart hazırsa, uygun pencerede (düşüş/ikinci dalga/yavaşlama ya da Israrcı birikim),
    /// son oturumdan 75 dk sonra ve bir kırılma noktasında.
    fn review_ready(&self, ctx: &TickCtx, review: Option<&ReviewDue>, s: &Signals) -> bool {
        self.review_in_order(ctx, review) && decide(s, 0) == Delivery::ShowNow
    }

    /// Pencere ve aralık uygun mu (kırılma noktasına bakmadan).
    fn review_in_order(&self, ctx: &TickCtx, review: Option<&ReviewDue>) -> bool {
        let Some(r) = review.filter(|r| r.cards_ready > 0) else {
            return false;
        };
        // Sınav yaklaşmış ve kart birikmişse: pencereye bakmadan, daha sık (Sakin modda değişmez).
        let exam_gap = match ctx.intensity {
            _ if r.exam_ready < EXAM_BACKLOG => None,
            Intensity::Insistent => Some(40 * 60),
            Intensity::Balanced => Some(60 * 60),
            Intensity::Calm => None,
        };
        let window_ok = exam_gap.is_some()
            || matches!(
                ctx.window,
                Window::Dip | Window::SecondWind | Window::WindDown
            )
            || (ctx.intensity == Intensity::Insistent && r.cards_ready >= REVIEW_BACKLOG);
        let gap = exam_gap.unwrap_or(REVIEW_GAP_SECS);
        let gap_ok = self
            .last_review_closed
            .is_none_or(|l| ctx.now_unix - l >= gap);
        window_ok && gap_ok
    }

    /// Kısa tekrar: "Unuttum" denen kartların arası dolduysa, pencereye bakmadan bir kırılma noktasında.
    /// Normal oturumlar arasında üst üste en fazla Israrcı 3 / Dengeli 1 / Sakin 0 kez.
    fn relearn_ready(&self, ctx: &TickCtx, review: Option<&ReviewDue>, s: &Signals) -> bool {
        if review.is_none_or(|r| r.relearn_ready == 0) {
            return false;
        }
        let max = match ctx.intensity {
            Intensity::Insistent => 3,
            Intensity::Balanced => 1,
            Intensity::Calm => 0,
        };
        let gap_ok = self
            .last_review_closed
            .max(self.last_relearn_closed)
            .is_none_or(|l| ctx.now_unix - l >= RELEARN_GAP_SECS);
        self.relearn_streak < max && gap_ok && decide(s, 0) == Delivery::ShowNow
    }

    pub fn tick_with_review(
        &mut self,
        ctx: &TickCtx,
        reminders: &[ReminderDue],
        review: Option<&ReviewDue>,
        cands: &[Candidate],
        s: &Signals,
    ) -> Option<ShowRequest> {
        self.track_presence(ctx, s);
        if self.showing.is_some() {
            return None;
        }
        if let Some(f) = &ctx.focus {
            return self.tick_focus(ctx, f, reminders, s);
        }
        self.focus_over_since = None;
        if let Some(decision) = self.tick_welcome(ctx, reminders, review, cands, s) {
            return decision;
        }
        if let Some(decision) = self.tick_reminders(ctx, reminders, s) {
            return decision;
        }
        if ctx.window == Window::Quiet || ctx.quiet_until.is_some_and(|q| q > ctx.now_unix) {
            self.pending = None;
            return None;
        }
        if let Some(item) = self.ritual_ready(ctx, s) {
            return self.show(item, ctx.now_unix);
        }
        if self.review_ready(ctx, review, s) {
            return self.show(Item::Review, ctx.now_unix);
        }
        if self.relearn_ready(ctx, review, s) {
            return self.show(Item::Relearn, ctx.now_unix);
        }
        if let Some(p) = &self.pending
            && !cands.iter().any(|c| c.task.id == p.task_id)
        {
            self.pending = None;
            return None;
        }
        if self.pending.is_none() {
            let id = pick_task(cands, ctx.window, ctx.now_unix, ctx.intensity)?;
            let chosen = cands.iter().find(|c| c.task.id == id)?;
            let base = min_gap_min(ctx.intensity, hours_to_due(&chosen.task, ctx.now_unix)) * 60;
            // Genelde başladığı saatlerde biraz sık, hep ertelediği saatlerde daha seyrek.
            let gap_secs = (base as f64 / chosen.learned.clamp(0.6, 1.25)).round() as i64;
            if self
                .last_closed
                .is_some_and(|l| ctx.now_unix - l < gap_secs)
            {
                return None;
            }
            self.pending = Some(Pending {
                task_id: id,
                since: ctx.now_unix,
            });
        }
        let p = self.pending.as_ref()?;
        let waited = u64::try_from(ctx.now_unix - p.since).unwrap_or(0);
        match decide(s, waited) {
            Delivery::ShowNow => {
                let p = self.pending.take()?;
                self.show(Item::Task(p.task_id), ctx.now_unix)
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
                picked_day: None,
                picked_rank: None,
                worked_min: 0,
            },
            shown_today: 0,
            day_end: None,
            learned: 1.0,
        }
    }

    fn ctx(now: i64, window: Window) -> TickCtx {
        TickCtx {
            now_unix: now,
            now_local: DateTime::from_timestamp(now, 0).unwrap().naive_utc(),
            window,
            intensity: Intensity::Insistent,
            quiet_until: None,
            focus: None,
            ritual: None,
            welcome: false,
        }
    }

    const SHOW: Signals = Signals {
        idle_secs: 30,
        fg_changed_secs_ago: None,
        mode: SystemMode::Normal,
        own_app_focused: false,
    };
    const TYPING: Signals = Signals {
        idle_secs: 1,
        fg_changed_secs_ago: Some(300),
        mode: SystemMode::Normal,
        own_app_focused: false,
    };

    #[test]
    fn respects_min_gap() {
        let mut core = SchedulerCore::default();
        core.force(Item::Task("önceki".into()), T - 60);
        core.on_closed(T);
        assert_eq!(
            core.tick(&ctx(T + 10 * 60, Window::Dip), &[], &[cand("a")], &SHOW),
            None
        );
        assert_eq!(
            core.tick(&ctx(T + 26 * 60, Window::Dip), &[], &[cand("a")], &SHOW),
            Some(ShowRequest::Show(Item::Task("a".into())))
        );
    }

    #[test]
    fn one_popup_at_a_time() {
        let mut core = SchedulerCore::default();
        assert!(
            core.tick(&ctx(T, Window::Dip), &[], &[cand("a"), cand("b")], &SHOW)
                .is_some()
        );
        assert!(core.is_showing());
        assert_eq!(
            core.tick(
                &ctx(T + 3600, Window::Dip),
                &[],
                &[cand("a"), cand("b")],
                &SHOW
            ),
            None
        );
    }

    #[test]
    fn resume_after_long_sleep_shows_single_popup() {
        let mut core = SchedulerCore::default();
        core.on_closed(T);
        let cands: Vec<_> = ["a", "b", "c", "d", "e"].into_iter().map(cand).collect();
        let later = T + 8 * 3600;
        assert!(
            core.tick(&ctx(later, Window::Dip), &[], &cands, &SHOW)
                .is_some()
        );
        assert_eq!(
            core.tick(&ctx(later + 5, Window::Dip), &[], &cands, &SHOW),
            None
        );
    }

    #[test]
    fn waits_for_breakpoint_then_shows() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(&ctx(T, Window::Dip), &[], &[cand("a")], &TYPING),
            None
        );
        assert!(core.is_pending());
        // 10 dk dolsa bile yazarken araya girmez…
        assert_eq!(
            core.tick(&ctx(T + 600, Window::Dip), &[], &[cand("a")], &TYPING),
            None
        );
        // …ilk kısa duraksamada gelir.
        let paused = Signals {
            idle_secs: 2,
            ..TYPING
        };
        assert_eq!(
            core.tick(&ctx(T + 605, Window::Dip), &[], &[cand("a")], &paused),
            Some(ShowRequest::Show(Item::Task("a".into())))
        );
    }

    #[test]
    fn pending_dropped_when_task_disappears() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(&ctx(T, Window::Dip), &[], &[cand("a")], &TYPING),
            None
        );
        assert!(core.is_pending());
        assert_eq!(core.tick(&ctx(T + 5, Window::Dip), &[], &[], &TYPING), None);
        assert!(!core.is_pending());
    }

    #[test]
    fn quiet_window_and_quiet_until_never_show() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(&ctx(T, Window::Quiet), &[], &[cand("a")], &SHOW),
            None
        );
        let mut c = ctx(T, Window::Dip);
        c.quiet_until = Some(T + 60);
        assert_eq!(core.tick(&c, &[], &[cand("a")], &SHOW), None);
    }

    #[test]
    fn stale_showing_released_only_when_window_missing_long_enough() {
        let mut core = SchedulerCore::default();
        assert!(
            core.tick(&ctx(T, Window::Dip), &[], &[cand("a")], &SHOW)
                .is_some()
        );
        assert!(!core.release_if_stale(T + 10, false));
        assert!(!core.release_if_stale(T + 600, true));
        assert!(core.is_showing());
        assert!(core.release_if_stale(T + 31, false));
        assert!(!core.is_showing());
        assert!(
            core.tick(
                &ctx(T + 31 + 26 * 60, Window::Dip),
                &[],
                &[cand("a")],
                &SHOW
            )
            .is_some()
        );
    }

    #[test]
    fn force_shows_immediately_and_close_resets() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.force(Item::Task("x".into()), T),
            ShowRequest::Show(Item::Task("x".into()))
        );
        assert!(core.is_showing());
        core.on_closed(T);
        assert!(!core.is_showing());
    }

    fn rem(id: &str, fire_at: i64, exact: bool) -> ReminderDue {
        ReminderDue {
            id: id.into(),
            fire_at,
            exact,
            flex_secs: if exact { 0 } else { 600 },
        }
    }
    const FULLSCREEN: Signals = Signals {
        idle_secs: 1,
        fg_changed_secs_ago: None,
        mode: SystemMode::Fullscreen,
        own_app_focused: false,
    };
    const LOCKED: Signals = Signals {
        idle_secs: 1,
        fg_changed_secs_ago: None,
        mode: SystemMode::Locked,
        own_app_focused: false,
    };
    fn show_rem(id: &str) -> Option<ShowRequest> {
        Some(ShowRequest::Show(Item::Reminder(id.into())))
    }

    #[test]
    fn exact_reminder_shows_even_while_typing() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(
                &ctx(T, Window::Peak),
                &[rem("ilac", T - 5, true)],
                &[],
                &TYPING
            ),
            show_rem("ilac")
        );
    }

    #[test]
    fn exact_reminder_shows_in_quiet_window() {
        let mut core = SchedulerCore::default();
        let c = ctx(T, Window::Quiet);
        assert_eq!(
            core.tick(&c, &[rem("ilac", T, true)], &[], &SHOW),
            show_rem("ilac")
        );
    }

    #[test]
    fn quiet_until_silences_even_exact_reminders_until_it_ends() {
        let mut core = SchedulerCore::default();
        let mut c = ctx(T, Window::Peak);
        c.quiet_until = Some(T + 3600);
        assert_eq!(core.tick(&c, &[rem("ilac", T, true)], &[], &SHOW), None);
        assert!(!core.is_showing());
        let mut later = ctx(T + 3600, Window::Peak);
        later.quiet_until = Some(T + 3600);
        assert_eq!(
            core.tick(&later, &[rem("ilac", T, true)], &[], &SHOW),
            show_rem("ilac")
        );
    }

    #[test]
    fn exact_reminder_toasts_in_fullscreen() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(
                &ctx(T, Window::Peak),
                &[rem("ilac", T, true)],
                &[],
                &FULLSCREEN
            ),
            Some(ShowRequest::Toast("ilac".into()))
        );
        assert!(!core.is_showing());
    }

    #[test]
    fn exact_reminder_waits_while_locked() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(
                &ctx(T, Window::Peak),
                &[rem("ilac", T, true)],
                &[cand("a")],
                &LOCKED
            ),
            None
        );
        assert_eq!(
            core.tick(
                &ctx(T + 900, Window::Peak),
                &[rem("ilac", T, true)],
                &[cand("a")],
                &SHOW
            ),
            show_rem("ilac")
        );
    }

    #[test]
    fn flexible_reminder_waits_for_breakpoint_then_deadline() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(
                &ctx(T, Window::Peak),
                &[rem("su", T, false)],
                &[cand("a")],
                &TYPING
            ),
            None
        );
        assert_eq!(
            core.tick(
                &ctx(T + 300, Window::Peak),
                &[rem("su", T, false)],
                &[cand("a")],
                &TYPING
            ),
            None
        );
        assert_eq!(
            core.tick(
                &ctx(T + 600, Window::Peak),
                &[rem("su", T, false)],
                &[cand("a")],
                &TYPING
            ),
            show_rem("su")
        );
        let mut core2 = SchedulerCore::default();
        assert_eq!(
            core2.tick(
                &ctx(T + 30, Window::Peak),
                &[rem("su", T, false)],
                &[],
                &SHOW
            ),
            show_rem("su")
        );
    }

    #[test]
    fn flexible_reminder_skipped_in_quiet_window() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(&ctx(T, Window::Quiet), &[rem("su", T, false)], &[], &SHOW),
            None
        );
    }

    #[test]
    fn reminder_beats_task_and_earliest_first() {
        let mut core = SchedulerCore::default();
        let rs = [rem("geç", T - 10, true), rem("erken", T - 100, true)];
        assert_eq!(
            core.tick(&ctx(T, Window::Dip), &rs, &[cand("a")], &SHOW),
            show_rem("erken")
        );
    }

    #[test]
    fn reminder_close_does_not_reset_task_gap() {
        let mut core = SchedulerCore::default();
        assert!(
            core.tick(&ctx(T, Window::Dip), &[], &[cand("a")], &SHOW)
                .is_some()
        );
        core.on_closed(T);
        assert_eq!(
            core.tick(
                &ctx(T + 20 * 60, Window::Dip),
                &[rem("su", T + 20 * 60, true)],
                &[cand("a")],
                &SHOW
            ),
            show_rem("su")
        );
        core.on_closed(T + 21 * 60);
        assert_eq!(
            core.tick(&ctx(T + 26 * 60, Window::Dip), &[], &[cand("a")], &SHOW),
            Some(ShowRequest::Show(Item::Task("a".into())))
        );
    }

    #[test]
    fn missed_reminders_show_once_each() {
        let mut core = SchedulerCore::default();
        let both = [rem("a", T - 7200, true), rem("b", T - 3600, true)];
        assert_eq!(
            core.tick(&ctx(T, Window::Dip), &both, &[], &SHOW),
            show_rem("a")
        );
        core.on_closed(T + 5);
        // çağıran mark_fired yaptığı için "a" listeden düşer
        assert_eq!(
            core.tick(&ctx(T + 6, Window::Dip), &both[1..], &[], &SHOW),
            show_rem("b")
        );
        core.on_closed(T + 10);
        assert_eq!(core.tick(&ctx(T + 11, Window::Dip), &[], &[], &SHOW), None);
    }

    #[test]
    fn exact_reminder_not_blocked_by_waiting_flexible() {
        let mut core = SchedulerCore::default();
        let rs = [rem("su", T - 300, false), rem("ilac", T, true)];
        assert_eq!(
            core.tick(&ctx(T, Window::Peak), &rs, &[], &TYPING),
            show_rem("ilac")
        );
    }

    #[test]
    fn flexible_window_is_honored_beyond_ten_minutes() {
        let mut core = SchedulerCore::default();
        let r = ReminderDue {
            id: "su".into(),
            fire_at: T,
            exact: false,
            flex_secs: 1800,
        };
        assert_eq!(
            core.tick(
                &ctx(T + 700, Window::Peak),
                std::slice::from_ref(&r),
                &[],
                &TYPING
            ),
            None
        );
        assert_eq!(
            core.tick(
                &ctx(T + 1800, Window::Peak),
                std::slice::from_ref(&r),
                &[],
                &TYPING
            ),
            show_rem("su")
        );
    }

    fn review(n: u32) -> ReviewDue {
        ReviewDue {
            cards_ready: n,
            ..ReviewDue::default()
        }
    }
    const REVIEW: Option<ShowRequest> = Some(ShowRequest::Show(Item::Review));

    #[test]
    fn review_session_in_dip_when_cards_ready() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Dip), &[], Some(&review(5)), &[], &SHOW),
            REVIEW
        );
        let mut empty = SchedulerCore::default();
        assert_eq!(
            empty.tick_with_review(&ctx(T, Window::Dip), &[], Some(&review(0)), &[], &SHOW),
            None
        );
    }

    #[test]
    fn no_review_in_peak_unless_insistent_backlog() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Peak), &[], Some(&review(5)), &[], &SHOW),
            None
        );
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Peak), &[], Some(&review(12)), &[], &SHOW),
            REVIEW
        );
        let mut calm = SchedulerCore::default();
        let mut c = ctx(T, Window::Peak);
        c.intensity = Intensity::Balanced;
        assert_eq!(
            calm.tick_with_review(&c, &[], Some(&review(12)), &[], &SHOW),
            None
        );
    }

    #[test]
    fn review_waits_for_breakpoint() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Dip), &[], Some(&review(5)), &[], &TYPING),
            None
        );
    }

    #[test]
    fn review_gap_75_min() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Dip), &[], Some(&review(5)), &[], &SHOW),
            REVIEW
        );
        core.on_closed(T);
        assert_eq!(
            core.tick_with_review(
                &ctx(T + 60 * 60, Window::Dip),
                &[],
                Some(&review(5)),
                &[],
                &SHOW
            ),
            None
        );
        assert_eq!(
            core.tick_with_review(
                &ctx(T + 76 * 60, Window::Dip),
                &[],
                Some(&review(5)),
                &[],
                &SHOW
            ),
            REVIEW
        );
    }

    #[test]
    fn review_close_does_not_reset_task_gap() {
        let mut core = SchedulerCore::default();
        core.force(Item::Task("önceki".into()), T - 60);
        core.on_closed(T);
        assert_eq!(
            core.tick_with_review(
                &ctx(T + 5 * 60, Window::Dip),
                &[],
                Some(&review(5)),
                &[cand("a")],
                &SHOW
            ),
            REVIEW
        );
        core.on_closed(T + 8 * 60);
        assert_eq!(
            core.tick_with_review(
                &ctx(T + 26 * 60, Window::Dip),
                &[],
                Some(&review(5)),
                &[cand("a")],
                &SHOW
            ),
            Some(ShowRequest::Show(Item::Task("a".into())))
        );
    }

    #[test]
    fn reminder_beats_review_beats_task() {
        let mut core = SchedulerCore::default();
        let rs = [rem("ilac", T, true)];
        assert_eq!(
            core.tick_with_review(
                &ctx(T, Window::Dip),
                &rs,
                Some(&review(5)),
                &[cand("a")],
                &SHOW
            ),
            show_rem("ilac")
        );
        core.on_closed(T + 5);
        assert_eq!(
            core.tick_with_review(
                &ctx(T + 6, Window::Dip),
                &[],
                Some(&review(5)),
                &[cand("a")],
                &SHOW
            ),
            REVIEW
        );
        core.on_closed(T + 60);
        assert_eq!(
            core.tick_with_review(
                &ctx(T + 61, Window::Dip),
                &[],
                Some(&review(5)),
                &[cand("a")],
                &SHOW
            ),
            Some(ShowRequest::Show(Item::Task("a".into())))
        );
    }

    #[test]
    fn quiet_until_blocks_review() {
        let mut core = SchedulerCore::default();
        let mut c = ctx(T, Window::Dip);
        c.quiet_until = Some(T + 600);
        assert_eq!(
            core.tick_with_review(&c, &[], Some(&review(30)), &[], &SHOW),
            None
        );
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Quiet), &[], Some(&review(30)), &[], &SHOW),
            None
        );
    }

    fn relearn(n: u32) -> ReviewDue {
        ReviewDue {
            cards_ready: n,
            relearn_ready: n,
            exam_ready: 0,
        }
    }

    #[test]
    fn forgotten_cards_come_back_after_ten_minutes_in_any_window() {
        let mut core = SchedulerCore::default();
        core.force(Item::Review, T);
        core.on_closed(T);
        let at = |core: &mut SchedulerCore, now| {
            core.tick_with_review(&ctx(now, Window::Peak), &[], Some(&relearn(2)), &[], &SHOW)
        };
        assert_eq!(at(&mut core, T + 9 * 60), None);
        assert_eq!(
            at(&mut core, T + 10 * 60),
            Some(ShowRequest::Show(Item::Relearn))
        );
    }

    #[test]
    fn relearn_is_limited_between_normal_sessions() {
        let mut core = SchedulerCore::default();
        let mut now = T;
        let mut shown = 0;
        for _ in 0..6 {
            now += 11 * 60;
            if core
                .tick_with_review(&ctx(now, Window::Peak), &[], Some(&relearn(1)), &[], &SHOW)
                .is_some()
            {
                shown += 1;
                core.on_closed(now);
            }
        }
        assert_eq!(shown, 3, "Israrcı: en fazla 3 kısa tekrar");
        // Normal oturum sayacı sıfırlar
        core.force(Item::Review, now);
        core.on_closed(now);
        assert_eq!(
            core.tick_with_review(
                &ctx(now + 11 * 60, Window::Peak),
                &[],
                Some(&relearn(1)),
                &[],
                &SHOW
            ),
            Some(ShowRequest::Show(Item::Relearn))
        );
    }

    #[test]
    fn relearn_respects_typing_quiet_and_calm() {
        let mut core = SchedulerCore::default();
        let r = relearn(1);
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Peak), &[], Some(&r), &[], &TYPING),
            None
        );
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Quiet), &[], Some(&r), &[], &SHOW),
            None
        );
        let mut calm = ctx(T, Window::Peak);
        calm.intensity = Intensity::Calm;
        assert_eq!(
            core.tick_with_review(&calm, &[], Some(&r), &[], &SHOW),
            None
        );
    }

    #[test]
    fn normal_session_wins_over_relearn_when_both_ready() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Dip), &[], Some(&relearn(3)), &[], &SHOW),
            Some(ShowRequest::Show(Item::Review))
        );
    }

    fn due_exact(id: &str) -> ReminderDue {
        ReminderDue {
            id: id.into(),
            fire_at: T,
            exact: true,
            flex_secs: 0,
        }
    }
    fn due_flex(id: &str) -> ReminderDue {
        ReminderDue {
            id: id.into(),
            fire_at: T,
            exact: false,
            flex_secs: 1800,
        }
    }
    fn focusing(now: i64, over: bool) -> TickCtx {
        TickCtx {
            focus: Some(FocusTick {
                id: "f1".into(),
                over,
            }),
            ..ctx(now, Window::Peak)
        }
    }
    const AWAY: Signals = Signals {
        idle_secs: 600,
        fg_changed_secs_ago: None,
        mode: SystemMode::Normal,
        own_app_focused: false,
    };

    #[test]
    fn focus_silences_everything_but_exact_reminders() {
        let mut core = SchedulerCore::default();
        let cands = [cand("a")];
        let r = ReviewDue {
            cards_ready: 20,
            relearn_ready: 3,
            exam_ready: 20,
        };
        let mut c = focusing(T, false);
        c.ritual = Some(Ritual::Morning);
        assert_eq!(
            core.tick_with_review(&c, &[due_flex("f")], Some(&r), &cands, &SHOW),
            None
        );
        assert_eq!(
            core.tick_with_review(
                &c,
                &[due_flex("f"), due_exact("e")],
                Some(&r),
                &cands,
                &SHOW
            ),
            Some(ShowRequest::Show(Item::Reminder("e".into())))
        );
    }

    #[test]
    fn focus_end_asks_at_a_pause_and_again_five_minutes_later_if_ignored() {
        let mut core = SchedulerCore::default();
        assert_eq!(core.tick(&focusing(T, true), &[], &[], &TYPING), None);
        // Yazıyor ama 2 dk'dan fazla beklemez
        assert_eq!(
            core.tick(&focusing(T + 120, true), &[], &[], &TYPING),
            Some(ShowRequest::Show(Item::FocusEnd("f1".into())))
        );
        core.on_closed(T + 130);
        assert_eq!(core.tick(&focusing(T + 200, true), &[], &[], &SHOW), None);
        assert_eq!(
            core.tick(&focusing(T + 430, true), &[], &[], &SHOW),
            Some(ShowRequest::Show(Item::FocusEnd("f1".into())))
        );
        core.on_closed(T + 440);
        // Yeni oturum beklemez
        let mut next = focusing(T + 450, true);
        next.focus = Some(FocusTick {
            id: "f2".into(),
            over: true,
        });
        assert_eq!(
            core.tick(&next, &[], &[], &SHOW),
            Some(ShowRequest::Show(Item::FocusEnd("f2".into())))
        );
    }

    #[test]
    fn focus_end_waits_for_return_and_fullscreen() {
        let mut core = SchedulerCore::default();
        assert_eq!(core.tick(&focusing(T, true), &[], &[], &AWAY), None);
        assert_eq!(
            core.tick(&focusing(T + 900, true), &[], &[], &FULLSCREEN),
            None
        );
        assert!(
            core.tick(&focusing(T + 905, true), &[], &[], &SHOW)
                .is_some()
        );
    }

    #[test]
    fn after_a_focus_question_tasks_keep_their_gap() {
        let mut core = SchedulerCore::default();
        core.force(Item::FocusEnd("f1".into()), T);
        core.on_closed(T);
        let cands = [cand("a")];
        assert_eq!(
            core.tick(&ctx(T + 60, Window::Dip), &[], &cands, &SHOW),
            None
        );
        assert!(
            core.tick(&ctx(T + 25 * 60, Window::Dip), &[], &cands, &SHOW)
                .is_some()
        );
    }

    #[test]
    fn rituals_come_at_a_breakpoint_and_not_right_after_another_popup() {
        let mut core = SchedulerCore::default();
        let at = |now| TickCtx {
            ritual: Some(Ritual::Morning),
            ..ctx(now, Window::WarmUp)
        };
        assert_eq!(core.tick(&at(T), &[], &[], &TYPING), None);
        assert_eq!(
            core.tick(&at(T + 5), &[], &[], &SHOW),
            Some(ShowRequest::Show(Item::Morning))
        );
        core.on_closed(T + 60);
        assert_eq!(core.tick(&at(T + 120), &[], &[], &SHOW), None);
        let mut evening = at(T + 60 + 300);
        evening.ritual = Some(Ritual::Evening);
        assert_eq!(
            core.tick(&evening, &[], &[], &SHOW),
            Some(ShowRequest::Show(Item::Evening))
        );
        // Sessiz pencerede sorulmaz
        let mut night = SchedulerCore::default();
        let mut q = at(T);
        q.window = Window::Quiet;
        assert_eq!(night.tick(&q, &[], &[], &SHOW), None);
    }

    fn welcoming(now: i64) -> TickCtx {
        TickCtx {
            welcome: true,
            ..ctx(now, Window::Dip)
        }
    }
    const BACK: Signals = Signals {
        idle_secs: 3,
        fg_changed_secs_ago: None,
        mode: SystemMode::Normal,
        own_app_focused: false,
    };

    #[test]
    fn return_collects_waiting_items_into_one_card() {
        let mut core = SchedulerCore::default();
        // Başta: kimse yokken bir şey gösterilmez
        let dues = [due_exact("a"), due_exact("b"), due_flex("c")];
        assert_eq!(core.tick(&welcoming(T), &dues, &[], &AWAY), None);
        // Döndü ama yazıyor: tek tek de açma, az bekle
        assert_eq!(core.tick(&welcoming(T + 10), &dues, &[], &TYPING), None);
        assert_eq!(
            core.tick(&welcoming(T + 15), &dues, &[], &BACK),
            Some(ShowRequest::Show(Item::Welcome))
        );
        core.on_closed(T + 40);
        // Bir kez: sonrasında tek hatırlatıcı normal gelir
        assert_eq!(
            core.tick(&welcoming(T + 60), &[due_exact("d")], &[], &BACK),
            Some(ShowRequest::Show(Item::Reminder("d".into())))
        );
    }

    #[test]
    fn a_single_waiting_reminder_is_shown_directly_unless_there_is_more() {
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(&welcoming(T), &[due_exact("a")], &[], &BACK),
            Some(ShowRequest::Show(Item::Reminder("a".into())))
        );
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(&welcoming(T), &[due_exact("a")], &[cand("g")], &BACK),
            Some(ShowRequest::Show(Item::Welcome))
        );
    }

    #[test]
    fn welcome_can_be_turned_off_and_follows_the_end_of_quiet() {
        let dues = [due_exact("a"), due_exact("b")];
        let mut core = SchedulerCore::default();
        assert_eq!(
            core.tick(&ctx(T, Window::Dip), &dues, &[], &BACK),
            Some(ShowRequest::Show(Item::Reminder("a".into())))
        );
        let mut core = SchedulerCore::default();
        core.tick(&welcoming(T), &[], &[], &BACK);
        let mut muted = welcoming(T + 60);
        muted.quiet_until = Some(T + 3600);
        assert_eq!(core.tick(&muted, &dues, &[], &BACK), None);
        assert_eq!(
            core.tick(&welcoming(T + 3601), &dues, &[], &BACK),
            Some(ShowRequest::Show(Item::Welcome))
        );
    }

    #[test]
    fn reminders_arriving_while_present_are_not_merged() {
        let mut core = SchedulerCore::default();
        core.tick(&welcoming(T), &[], &[], &BACK);
        let dues = [due_exact("a"), due_exact("b")];
        assert_eq!(
            core.tick(&welcoming(T + 60), &dues, &[], &BACK),
            Some(ShowRequest::Show(Item::Reminder("a".into())))
        );
    }

    #[test]
    fn a_near_exam_makes_reviews_more_frequent() {
        let r = ReviewDue {
            cards_ready: 6,
            relearn_ready: 0,
            exam_ready: 6,
        };
        let mut core = SchedulerCore::default();
        // Zirve penceresinde bile
        assert_eq!(
            core.tick_with_review(&ctx(T, Window::Peak), &[], Some(&r), &[], &SHOW),
            Some(ShowRequest::Show(Item::Review))
        );
        core.on_closed(T);
        let at = |core: &mut SchedulerCore, now| {
            core.tick_with_review(&ctx(now, Window::Peak), &[], Some(&r), &[], &SHOW)
        };
        assert_eq!(at(&mut core, T + 39 * 60), None);
        assert!(at(&mut core, T + 40 * 60).is_some());
        // Sakin modda normal kurallar
        let mut calm = ctx(T, Window::Peak);
        calm.intensity = Intensity::Calm;
        assert_eq!(
            SchedulerCore::default().tick_with_review(&calm, &[], Some(&r), &[], &SHOW),
            None
        );
        // Gece susar
        assert_eq!(
            SchedulerCore::default().tick_with_review(
                &ctx(T, Window::Quiet),
                &[],
                Some(&r),
                &[],
                &SHOW
            ),
            None
        );
    }

    #[test]
    fn learned_hours_stretch_or_shorten_the_gap() {
        let gap_ok = |learned: f64, minutes: i64| {
            let mut core = SchedulerCore::default();
            core.force(Item::Task("x".into()), T);
            core.on_closed(T);
            let mut k = cand("a");
            k.learned = learned;
            core.tick(&ctx(T + minutes * 60, Window::Dip), &[], &[k], &SHOW)
                .is_some()
        };
        assert!(gap_ok(1.0, 25) && !gap_ok(1.0, 24));
        assert!(gap_ok(1.5, 20) && !gap_ok(1.5, 19));
        assert!(!gap_ok(0.6, 40) && gap_ok(0.6, 42));
    }

    #[test]
    fn focus_question_waits_while_muted() {
        let mut core = SchedulerCore::default();
        let mut c = focusing(T, true);
        c.quiet_until = Some(T + 600);
        assert_eq!(core.tick(&c, &[due_exact("e")], &[], &SHOW), None);
        assert_eq!(
            core.tick(&focusing(T + 601, true), &[], &[], &SHOW),
            Some(ShowRequest::Show(Item::FocusEnd("f1".into())))
        );
    }
}
