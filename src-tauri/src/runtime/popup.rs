//! Pop-up içeriği: gösterilecek öğeyi hazırlar, nudge kaydı açar ve pop-up penceresine gönderir.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use super::windows::show_popup_no_activate;
use super::{AppState, EV_POPUP_SHOW, emit_reminders_changed, lock, now_unix};
use crate::clock::SystemClock;
use crate::db::{cards, profile, reminders, tasks};
use crate::domain::{Card, Reminder, Task};
use crate::engine::fsrs::{CardState, Memory, preview};
use crate::engine::scheduler::Item;
use crate::error::{AppError, AppResult};

#[derive(Serialize, Clone, Debug)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PopupItem {
    Task {
        task: Task,
    },
    Reminder {
        reminder: Reminder,
    },
    /// Tekrar oturumu: kartlar ve her kart için Again/Hard/Good/Easy sonrası süreler (saniye).
    Review {
        cards: Vec<Card>,
        previews: Vec<[i64; 4]>,
        /// Az önce unutulan kartların kısa tekrarı mı.
        short: bool,
    },
}

/// Oturumdaki en fazla kart sayısı.
pub const SESSION_SIZE: u32 = 5;

/// Oturum kartları: önce vadesi gelmişler (en gecikmiş önce), yer kalırsa günlük sınır dahilinde yeni kartlar.
/// `deck` verilirse ("bu kategoriyi çalış") sadece o kategoriden kartlar gelir.
pub fn build_session(
    db: &rusqlite::Connection,
    now: i64,
    deck: Option<&str>,
) -> AppResult<Vec<Card>> {
    let settings = profile::get_settings(db)?;
    let prof = profile::get_profile(db)?;
    let size = SESSION_SIZE as usize;
    // Bir ters kart çiftinin iki yüzü aynı oturuma girmez; aday havuzu geniş tutulur.
    let mut session =
        cards::bury_siblings(cards::due_review(db, now, SESSION_SIZE * 4, deck)?, size);
    let left = cards::counts(
        db,
        now,
        super::day_start_unix(prof.as_ref()),
        settings.new_per_day,
        deck,
    )?
    .new_available as usize;
    let room = size.saturating_sub(session.len()).min(left);
    if room > 0 {
        let pool: Vec<Card> = session
            .iter()
            .cloned()
            .chain(cards::new_cards(db, SESSION_SIZE * 4, deck)?)
            .collect();
        let fresh: Vec<Card> = cards::bury_siblings(pool, usize::MAX)
            .into_iter()
            .skip(session.len())
            .take(room)
            .collect();
        session.extend(fresh);
    }
    Ok(session)
}

/// Kart için düğme altı ipuçları (saniye).
pub fn card_previews(card: &Card, now: i64) -> [i64; 4] {
    let mem = match (card.state, card.stability, card.difficulty) {
        (CardState::New, _, _) => None,
        (_, Some(stability), Some(difficulty)) => Some(Memory {
            stability,
            difficulty,
        }),
        _ => None,
    };
    let elapsed = card
        .last_review_at
        .map_or(0.0, |l| (now - l).max(0) as f64 / 86_400.0);
    preview(mem, elapsed).map(|d| d.num_seconds())
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PopupPayload {
    pub nudge_id: String,
    pub item: PopupItem,
    pub sound_enabled: bool,
    pub mascot_enabled: bool,
    pub theme: crate::domain::Theme,
}

fn payload(
    db: &rusqlite::Connection,
    nudge_id: String,
    item: PopupItem,
) -> AppResult<PopupPayload> {
    // Ayarlar okunamasa bile pop-up gösterilsin (olay zaten "gösterildi" diye işlendi).
    let s = profile::get_settings(db).unwrap_or_default();
    Ok(PopupPayload {
        nudge_id,
        item,
        sound_enabled: s.sound_enabled,
        theme: s.theme,
        mascot_enabled: s.mascot_enabled,
    })
}

fn load(db: &rusqlite::Connection, item: &Item, deck: Option<&str>) -> AppResult<PopupItem> {
    Ok(match item {
        Item::Task(id) => PopupItem::Task {
            task: tasks::get(db, id)?,
        },
        Item::Reminder(id) => PopupItem::Reminder {
            reminder: reminders::get(db, id)?,
        },
        Item::Review | Item::Relearn => {
            let now = now_unix();
            let short = *item == Item::Relearn;
            let cards = if short {
                cards::bury_siblings(
                    cards::relearn_due(db, now, SESSION_SIZE * 4)?,
                    SESSION_SIZE as usize,
                )
            } else {
                build_session(db, now, deck)?
            };
            if cards.is_empty() {
                return Err(AppError::NotFound("review cards".into()));
            }
            let previews = cards.iter().map(|c| card_previews(c, now)).collect();
            PopupItem::Review {
                cards,
                previews,
                short,
            }
        }
    })
}

fn kind_and_id(item: &Item) -> (&'static str, &str) {
    match item {
        Item::Task(id) => ("task", id),
        Item::Reminder(id) => ("reminder", id),
        Item::Review => ("review", "session"),
        Item::Relearn => ("review", "relearn"),
    }
}

/// Öğeyi pop-up'ta gösterir, nudge kaydı açar; hatırlatıcıysa bir sonraki oluşuma ilerletir.
pub fn show_item(app: &AppHandle, item: &Item) -> AppResult<()> {
    let state = app.state::<AppState>();
    let payload = {
        let db = lock(&state.db);
        let deck = lock(&state.review_deck).clone();
        let content = load(&db, item, deck.as_deref())?;
        let (kind, id) = kind_and_id(item);
        let now = now_unix();
        let nudge_id = profile::log_nudge_shown(&db, kind, id, now)?;
        if let Item::Reminder(rid) = item {
            reminders::mark_shown(&db, rid, &SystemClock, now)?;
        }
        payload(&db, nudge_id, content)?
    };
    *lock(&state.current_nudge) = Some(payload.nudge_id.clone());
    if matches!(item, Item::Reminder(_)) {
        emit_reminders_changed(app);
    }
    if !show_popup_no_activate(app) {
        return Err(AppError::Other("popup window could not be created".into()));
    }
    app.emit_to("popup", EV_POPUP_SHOW, payload)
        .map_err(|e| AppError::Other(e.to_string()))?;
    Ok(())
}

pub fn show_task(app: &AppHandle, task_id: &str) -> AppResult<()> {
    show_item(app, &Item::Task(task_id.to_owned()))
}

/// Tam ekran/sunum sırasında tam saatli hatırlatıcı: Windows köşe bildirimi.
pub fn toast_reminder(app: &AppHandle, reminder_id: &str) -> AppResult<()> {
    let state = app.state::<AppState>();
    let title = {
        let db = lock(&state.db);
        let r = reminders::get(&db, reminder_id)?;
        let now = now_unix();
        let nudge = profile::log_nudge_shown(&db, "reminder", reminder_id, now)?;
        profile::log_nudge_action(&db, &nudge, "toast", now)?;
        reminders::mark_shown(&db, reminder_id, &SystemClock, now)?;
        r.title
    };
    emit_reminders_changed(app);
    app.notification()
        .builder()
        .title(title)
        .body("Hadi! Tam zamanı.")
        .show()
        .map_err(|e| AppError::Other(e.to_string()))
}

/// Şu an gösterilen pop-up (pop-up sayfası geç yüklenirse içeriği buradan alır).
pub fn current_popup(app: &AppHandle) -> AppResult<Option<PopupPayload>> {
    let state = app.state::<AppState>();
    let Some(item) = lock(&state.core).showing_item().cloned() else {
        return Ok(None);
    };
    let Some(nudge_id) = lock(&state.current_nudge).clone() else {
        return Ok(None);
    };
    let db = lock(&state.db);
    let deck = lock(&state.review_deck).clone();
    let content = load(&db, &item, deck.as_deref())?;
    Ok(Some(payload(&db, nudge_id, content)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::CardKind;

    fn card(state: CardState, s: Option<f64>) -> Card {
        Card {
            id: "x".into(),
            kind: CardKind::Qa,
            front: "a".into(),
            back: Some("b".into()),
            pair_id: None,
            deck: "Genel".into(),
            state,
            stability: s,
            difficulty: s.map(|_| 5.0),
            due_at: None,
            last_review_at: Some(0),
            reps: 1,
            lapses: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn previews_use_the_four_ratings() {
        let review = card_previews(&card(CardState::Review, Some(20.0)), 20 * 86_400);
        assert!(review[1] >= 86_400, "review Hard is days: {review:?}");
        let relearning = card_previews(&card(CardState::Relearning, Some(3.0)), 60);
        assert_eq!(relearning[0], 10 * 60, "Unuttum is 10 min");
        assert!(
            relearning[1] >= 86_400,
            "Zor is at least a day: {relearning:?}"
        );
    }
}
