use tauri::{AppHandle, Emitter, State};

use crate::clock::SystemClock;
use crate::db::{cards, decks, profile};
use crate::domain::{Card, Deck, DeckCounts, NewCard};
use crate::engine::fsrs::Rating;
use crate::engine::scheduler::Item;
use crate::error::{AppError, AppResult};
use crate::runtime::{AppState, clear_popup_state, day_start_unix, lock, now_unix, show_item};

pub const EV_CARDS_CHANGED: &str = "cards:changed";

fn changed(app: &AppHandle) {
    let _ = app.emit(EV_CARDS_CHANGED, ());
}

#[tauri::command]
pub fn cards_list(state: State<'_, AppState>, query: Option<String>) -> AppResult<Vec<Card>> {
    cards::list(&lock(&state.db), query.as_deref())
}

#[tauri::command]
pub fn cards_counts(state: State<'_, AppState>, deck: Option<String>) -> AppResult<DeckCounts> {
    let db = lock(&state.db);
    let settings = profile::get_settings(&db)?;
    let prof = profile::get_profile(&db)?;
    cards::counts(
        &db,
        now_unix(),
        day_start_unix(prof.as_ref()),
        settings.new_per_day,
        deck.as_deref(),
    )
}

#[tauri::command]
pub fn decks_list(state: State<'_, AppState>) -> AppResult<Vec<Deck>> {
    let db = lock(&state.db);
    let now = now_unix();
    let prof = profile::get_profile(&db)?;
    let mut v = decks::list(&db, now)?;
    decks::add_exam_info(
        &db,
        &mut v,
        &SystemClock,
        now,
        day_start_unix(prof.as_ref()),
    )?;
    Ok(v)
}

/// Kategorinin sınav gününü koyar (YYYY-AA-GG) ya da kaldırır.
#[tauri::command]
pub fn deck_set_exam(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    day: Option<String>,
) -> AppResult<()> {
    decks::set_exam(
        &lock(&state.db),
        &name,
        day.as_deref(),
        &SystemClock,
        now_unix(),
    )?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn deck_create(app: AppHandle, state: State<'_, AppState>, name: String) -> AppResult<String> {
    let n = decks::create(&lock(&state.db), &name, now_unix())?;
    changed(&app);
    Ok(n)
}

#[tauri::command]
pub fn deck_rename(
    app: AppHandle,
    state: State<'_, AppState>,
    old: String,
    name: String,
) -> AppResult<String> {
    let n = decks::rename(&lock(&state.db), &old, &name, now_unix())?;
    changed(&app);
    Ok(n)
}

#[tauri::command]
pub fn deck_delete(app: AppHandle, state: State<'_, AppState>, name: String) -> AppResult<()> {
    decks::delete(&lock(&state.db), &name, now_unix())?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn card_set_deck(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    deck: String,
) -> AppResult<Card> {
    let c = cards::set_deck(&lock(&state.db), &id, &deck, now_unix())?;
    changed(&app);
    Ok(c)
}

#[tauri::command]
pub fn card_create(
    app: AppHandle,
    state: State<'_, AppState>,
    input: NewCard,
) -> AppResult<Vec<Card>> {
    let v = cards::create(&lock(&state.db), input, now_unix())?;
    changed(&app);
    Ok(v)
}

#[tauri::command]
pub fn cards_create_many(
    app: AppHandle,
    state: State<'_, AppState>,
    inputs: Vec<NewCard>,
) -> AppResult<u32> {
    let n = cards::create_many(&lock(&state.db), inputs, now_unix())?;
    changed(&app);
    Ok(n)
}

#[tauri::command]
pub fn card_update(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    front: String,
    back: Option<String>,
) -> AppResult<Card> {
    let c = cards::update_text(&lock(&state.db), &id, &front, back.as_deref(), now_unix())?;
    changed(&app);
    Ok(c)
}

#[tauri::command]
pub fn card_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    cards::soft_delete(&lock(&state.db), &id, now_unix())?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn review_answer(
    app: AppHandle,
    state: State<'_, AppState>,
    card_id: String,
    rating: Rating,
) -> AppResult<ReviewResult> {
    let now = now_unix();
    let (card, previews) = {
        let db = lock(&state.db);
        let card = cards::apply_review(&db, &card_id, rating, now)?;
        let previews = crate::runtime::popup::card_previews(&db, &card, now)?;
        (card, previews)
    };
    changed(&app);
    Ok(ReviewResult { card, previews })
}

#[derive(serde::Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ReviewResult {
    pub card: Card,
    pub previews: [i64; 4],
}

/// Serbest tekrarda verilen cevap: FSRS'e işlenmez; "Unuttum" ise kart asıl tekrara hemen alınır.
#[tauri::command]
pub fn review_practice_answer(
    app: AppHandle,
    state: State<'_, AppState>,
    card_id: String,
    rating: Rating,
) -> AppResult<()> {
    if rating == Rating::Again {
        cards::pull_due(&lock(&state.db), &card_id, now_unix())?;
        changed(&app);
    }
    Ok(())
}

/// "Şimdi çalış": zamanlamayı atlayıp tekrar oturumunu pop-up'ta açar.
/// `practice`: vadesi gelmemiş soru-cevap kartlarını da serbestçe tekrar ettirir.
/// Pencere oluşturma ana iş parçacığını beklediği için async.
#[tauri::command]
pub async fn review_start_now(
    app: AppHandle,
    state: State<'_, AppState>,
    deck: Option<String>,
    practice: Option<bool>,
) -> AppResult<()> {
    if lock(&state.core).is_showing() {
        return Err(AppError::Other("popup busy".into()));
    }
    *lock(&state.review_deck) = deck;
    *lock(&state.review_practice) = practice.unwrap_or(false);
    lock(&state.core).force(Item::Review, now_unix());
    if let Err(e) = show_item(&app, &Item::Review) {
        clear_popup_state(&state);
        return Err(e);
    }
    Ok(())
}

#[derive(serde::Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub enum ImportFormat {
    Csv,
    AnkiTxt,
}

/// Dosya içeriğini (metin) içe aktarır; eklenen kart sayısını döndürür. Hepsi ya da hiçbiri.
#[tauri::command]
pub fn cards_import(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    format: ImportFormat,
    deck: Option<String>,
) -> AppResult<u32> {
    let mut inputs = match format {
        ImportFormat::Csv => crate::engine::cardio::parse_csv(&text)?,
        ImportFormat::AnkiTxt => crate::engine::cardio::parse_anki_txt(&text),
    };
    for i in &mut inputs {
        i.deck.clone_from(&deck);
    }
    if inputs.is_empty() {
        return Err(AppError::Validation("no cards".into()));
    }
    let n = cards::create_many(&lock(&state.db), inputs, now_unix())?;
    changed(&app);
    Ok(n)
}

#[tauri::command]
pub fn cards_export_csv(state: State<'_, AppState>) -> AppResult<String> {
    crate::engine::cardio::export_csv(&cards::list(&lock(&state.db), None)?)
}
