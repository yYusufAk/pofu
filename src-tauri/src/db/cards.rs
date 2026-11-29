//! Ezber kartları deposu ve FSRS uygulaması.

use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};
use uuid::Uuid;

use crate::domain::{Card, CardKind, DeckCounts, NewCard};
use crate::engine::fsrs::{CardState, Memory, Rating, due_after, next_state, schedule};
use crate::error::{AppError, AppResult};

const MAX_TEXT: usize = 500;
const COLS: &str = "id, kind, front, back, pair_id, deck, state, stability, difficulty, due_at, last_review_at, reps, lapses, created_at, updated_at";

fn state_str(s: CardState) -> &'static str {
    match s {
        CardState::New => "new",
        CardState::Learning => "learning",
        CardState::Review => "review",
        CardState::Relearning => "relearning",
    }
}

fn parse_state(s: &str) -> CardState {
    match s {
        "learning" => CardState::Learning,
        "review" => CardState::Review,
        "relearning" => CardState::Relearning,
        _ => CardState::New,
    }
}

fn row_to_card(r: &Row) -> rusqlite::Result<Card> {
    let kind: String = r.get(1)?;
    let state: String = r.get(6)?;
    Ok(Card {
        id: r.get(0)?,
        kind: if kind == "qa" {
            CardKind::Qa
        } else {
            CardKind::Exposure
        },
        front: r.get(2)?,
        back: r.get(3)?,
        pair_id: r.get(4)?,
        deck: r.get(5)?,
        state: parse_state(&state),
        stability: r.get(7)?,
        difficulty: r.get(8)?,
        due_at: r.get(9)?,
        last_review_at: r.get(10)?,
        reps: r.get(11)?,
        lapses: r.get(12)?,
        created_at: r.get(13)?,
        updated_at: r.get(14)?,
    })
}

fn clean(s: &str) -> String {
    s.trim().chars().take(MAX_TEXT).collect()
}

/// (tür, ön, arka) — arka yüz doluysa soru-cevap, boşsa hatırlatma kartı. Soru-cevapta arka yüz zorunlu.
fn normalize(
    kind: CardKind,
    front: &str,
    back: Option<&str>,
) -> AppResult<(CardKind, String, Option<String>)> {
    let front = clean(front);
    if front.is_empty() {
        return Err(AppError::Validation("front".into()));
    }
    let back = back.map(clean).filter(|b| !b.is_empty());
    match (kind, back) {
        (CardKind::Qa, None) => Err(AppError::Validation("back".into())),
        (_, Some(b)) => Ok((CardKind::Qa, front, Some(b))),
        (CardKind::Exposure, None) => Ok((CardKind::Exposure, front, None)),
    }
}

fn kind_str(k: CardKind) -> &'static str {
    match k {
        CardKind::Qa => "qa",
        CardKind::Exposure => "exposure",
    }
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Card> {
    conn.query_row(
        &format!("SELECT {COLS} FROM cards WHERE id = ?1 AND deleted_at IS NULL"),
        [id],
        row_to_card,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound(id.to_string()))
}

fn query(conn: &Connection, where_sql: &str, p: &[&dyn ToSql]) -> AppResult<Vec<Card>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM cards WHERE deleted_at IS NULL AND {where_sql}"
    ))?;
    let rows = stmt.query_map(p, row_to_card)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn insert(
    conn: &Connection,
    kind: CardKind,
    front: &str,
    back: Option<&str>,
    pair: Option<&str>,
    deck: &str,
    now: i64,
) -> AppResult<String> {
    let id = Uuid::now_v7().to_string();
    conn.execute(
        "INSERT INTO cards (id, kind, front, back, pair_id, deck, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, kind_str(kind), front, back, pair, deck, now],
    )?;
    Ok(id)
}

/// Kart(lar)ı ekler. `reverse` soru-cevapta ön/arka yer değiştirmiş ikinci bir kart da ekler; ikisi aynı `pair_id`'yi taşır.
pub fn create(conn: &Connection, input: NewCard, now: i64) -> AppResult<Vec<Card>> {
    let (kind, front, back) = normalize(input.kind, &input.front, input.back.as_deref())?;
    let reverse = input.reverse && kind == CardKind::Qa;
    let pair = reverse.then(|| Uuid::now_v7().to_string());
    let deck = super::decks::ensure(conn, input.deck.as_deref(), now)?;
    let mut ids = vec![insert(
        conn,
        kind,
        &front,
        back.as_deref(),
        pair.as_deref(),
        &deck,
        now,
    )?];
    if let (true, Some(b)) = (reverse, back.as_deref()) {
        ids.push(insert(
            conn,
            kind,
            b,
            Some(&front),
            pair.as_deref(),
            &deck,
            now,
        )?);
    }
    ids.iter().map(|id| get(conn, id)).collect()
}

/// Toplu ekleme: hepsi ya da hiçbiri. Eklenen kart sayısını (ters kartlar dahil) döndürür.
pub fn create_many(conn: &Connection, inputs: Vec<NewCard>, now: i64) -> AppResult<u32> {
    // Hata olursa düşürülen transaction kendiliğinden geri alınır; bağlantı açık işlemde kalmaz.
    let tx = conn.unchecked_transaction()?;
    let mut n = 0u32;
    for input in inputs {
        n += u32::try_from(create(&tx, input, now)?.len()).unwrap_or(0);
    }
    tx.commit()?;
    Ok(n)
}

/// Kartı bütün alanlarıyla ekler (yedekten geri yükleme).
pub fn insert_full(conn: &Connection, c: &Card) -> AppResult<()> {
    conn.execute(
        &format!(
            "INSERT INTO cards ({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)"
        ),
        params![
            c.id,
            kind_str(c.kind),
            c.front,
            c.back,
            c.pair_id,
            c.deck,
            state_str(c.state),
            c.stability,
            c.difficulty,
            c.due_at,
            c.last_review_at,
            c.reps,
            c.lapses,
            c.created_at,
            c.updated_at
        ],
    )?;
    Ok(())
}

/// Metni değiştirir; öğrenme ilerlemesi korunur. Ters eşi de güncellenir (arka yüz silinirse eşlik çözülür).
pub fn update_text(
    conn: &Connection,
    id: &str,
    front: &str,
    back: Option<&str>,
    now: i64,
) -> AppResult<Card> {
    let old = get(conn, id)?;
    let (kind, front, back) = normalize(
        if back.is_some_and(|b| !b.trim().is_empty()) {
            CardKind::Qa
        } else {
            CardKind::Exposure
        },
        front,
        back,
    )?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE cards SET kind=?2, front=?3, back=?4, updated_at=?5 WHERE id=?1 AND deleted_at IS NULL",
        params![id, kind_str(kind), front, back, now],
    )?;
    match (&old.pair_id, &back) {
        (Some(pair), Some(b)) => tx.execute(
            "UPDATE cards SET front=?3, back=?4, updated_at=?5 WHERE pair_id=?1 AND id != ?2 AND deleted_at IS NULL",
            params![pair, id, b, front, now],
        )?,
        (Some(pair), None) => tx.execute(
            "UPDATE cards SET pair_id=NULL, updated_at=?2 WHERE pair_id=?1",
            params![pair, now],
        )?,
        (None, _) => 0,
    };
    tx.commit()?;
    get(conn, id)
}

/// Kartı (ve varsa ters eşini) başka bir kategoriye taşır.
pub fn set_deck(conn: &Connection, id: &str, deck: &str, now: i64) -> AppResult<Card> {
    let card = get(conn, id)?;
    let deck = super::decks::ensure(conn, Some(deck), now)?;
    match card.pair_id {
        Some(pair) => conn.execute(
            "UPDATE cards SET deck=?2, updated_at=?3 WHERE pair_id=?1 AND deleted_at IS NULL",
            params![pair, deck, now],
        )?,
        None => conn.execute(
            "UPDATE cards SET deck=?2, updated_at=?3 WHERE id=?1",
            params![id, deck, now],
        )?,
    };
    get(conn, id)
}

/// Kartı (ve varsa ters eşini) siler.
pub fn soft_delete(conn: &Connection, id: &str, now: i64) -> AppResult<()> {
    let card = get(conn, id)?;
    match card.pair_id {
        Some(pair) => conn.execute(
            "UPDATE cards SET deleted_at=?2, updated_at=?2 WHERE pair_id=?1 AND deleted_at IS NULL",
            params![pair, now],
        )?,
        None => conn.execute(
            "UPDATE cards SET deleted_at=?2, updated_at=?2 WHERE id=?1",
            params![id, now],
        )?,
    };
    Ok(())
}

pub fn list(conn: &Connection, q: Option<&str>) -> AppResult<Vec<Card>> {
    match q.map(str::trim).filter(|s| !s.is_empty()) {
        Some(q) => {
            let like = format!("%{q}%");
            query(
                conn,
                "(front LIKE ?1 OR back LIKE ?1) ORDER BY created_at DESC",
                &[&like],
            )
        }
        None => query(conn, "1=1 ORDER BY created_at DESC", &[]),
    }
}

/// Az önce unutulmuş kart: "Unuttum" sonrası kısa arayla (≤1 sa) planlanmış öğrenme/yeniden öğrenme kartı.
const FORGOTTEN: &str = "(state IN ('learning','relearning') AND last_review_at IS NOT NULL AND due_at - last_review_at <= 3600)";

/// Kısa arası dolmuş unutulan kartlar (kısa tekrar oturumu için).
pub fn relearn_due(conn: &Connection, now: i64, limit: u32) -> AppResult<Vec<Card>> {
    query(
        conn,
        &format!("{FORGOTTEN} AND due_at <= ?1 ORDER BY due_at LIMIT ?2"),
        &[&now, &limit],
    )
}

pub fn relearn_count(conn: &Connection, now: i64) -> AppResult<u32> {
    Ok(conn.query_row(
        &format!(
            "SELECT COUNT(*) FROM cards WHERE deleted_at IS NULL AND {FORGOTTEN} AND due_at <= ?1"
        ),
        [now],
        |r| r.get(0),
    )?)
}

/// Vadesi gelmiş (yeni olmayan) kartlar: önce az önce unutulanlar, sonra en gecikmiş olanlar.
/// `deck` verilirse sadece o kategori.
pub fn due_review(
    conn: &Connection,
    now: i64,
    limit: u32,
    deck: Option<&str>,
) -> AppResult<Vec<Card>> {
    query(
        conn,
        &format!(
            "state != 'new' AND due_at IS NOT NULL AND due_at <= ?1 AND (?3 IS NULL OR deck = ?3) ORDER BY {FORGOTTEN} DESC, due_at LIMIT ?2"
        ),
        &[&now, &limit, &deck],
    )
}

/// Bir ters kart çiftinden sadece ilki kalır (Anki'deki "kardeşleri göm"); en fazla `limit` kart.
pub fn bury_siblings(cards: Vec<Card>, limit: usize) -> Vec<Card> {
    let mut seen = std::collections::HashSet::new();
    cards
        .into_iter()
        .filter(|c| c.pair_id.as_ref().is_none_or(|p| seen.insert(p.clone())))
        .take(limit)
        .collect()
}

/// Henüz hiç çalışılmamış kartlar, eklenme sırasıyla.
pub fn new_cards(conn: &Connection, limit: u32, deck: Option<&str>) -> AppResult<Vec<Card>> {
    query(
        conn,
        "state = 'new' AND (?2 IS NULL OR deck = ?2) ORDER BY created_at LIMIT ?1",
        &[&limit, &deck],
    )
}

/// `since`'ten beri yapılan tekrar sayısı.
pub fn reviews_since(conn: &Connection, since: i64) -> AppResult<u32> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM review_logs WHERE reviewed_at >= ?1",
        [since],
        |r| r.get(0),
    )?)
}

/// `since`'ten beri ilk kez çalışılan kart sayısı (günlük yeni kart sınırı için).
pub fn new_introduced_since(conn: &Connection, since: i64) -> AppResult<u32> {
    Ok(conn.query_row(
        "SELECT COUNT(DISTINCT card_id) FROM review_logs WHERE state_before='new' AND reviewed_at >= ?1",
        [since],
        |r| r.get(0),
    )?)
}

pub fn counts(
    conn: &Connection,
    now: i64,
    day_start: i64,
    new_per_day: u8,
    deck: Option<&str>,
) -> AppResult<DeckCounts> {
    let one = |sql: &str, p: &[&dyn ToSql]| -> AppResult<u32> {
        Ok(conn.query_row(sql, p, |r| r.get(0))?)
    };
    let due = one(
        "SELECT COUNT(*) FROM cards WHERE deleted_at IS NULL AND state != 'new' AND due_at <= ?1 AND (?2 IS NULL OR deck = ?2)",
        &[&now, &deck],
    )?;
    let new_total = one(
        "SELECT COUNT(*) FROM cards WHERE deleted_at IS NULL AND state = 'new' AND (?1 IS NULL OR deck = ?1)",
        &[&deck],
    )?;
    let total = one(
        "SELECT COUNT(*) FROM cards WHERE deleted_at IS NULL AND (?1 IS NULL OR deck = ?1)",
        &[&deck],
    )?;
    let left_today = u32::from(new_per_day).saturating_sub(new_introduced_since(conn, day_start)?);
    Ok(DeckCounts {
        due,
        new_available: new_total.min(left_today),
        total,
    })
}

/// Bir cevabı uygular: FSRS ile yeni bellek, sonraki tekrar zamanı ve durum; tekrar kaydı yazar.
pub fn apply_review(conn: &Connection, id: &str, rating: Rating, now: i64) -> AppResult<Card> {
    let card = get(conn, id)?;
    let elapsed = card
        .last_review_at
        .map_or(0.0, |l| (now - l).max(0) as f64 / 86_400.0);
    let mem = match (card.state, card.stability, card.difficulty) {
        (CardState::New, _, _) => None,
        (_, Some(stability), Some(difficulty)) => Some(Memory {
            stability,
            difficulty,
        }),
        _ => None,
    };
    let next = schedule(mem, elapsed, rating);
    let due = now + due_after(&next, rating).num_seconds();
    let state = next_state(card.state, rating);
    let lapse = u32::from(card.state == CardState::Review && rating == Rating::Again);
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO review_logs (id, card_id, rating, state_before, elapsed_days, reviewed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![Uuid::now_v7().to_string(), id, rating as u8, state_str(card.state), elapsed, now],
    )?;
    tx.execute(
        "UPDATE cards SET state=?2, stability=?3, difficulty=?4, due_at=?5, last_review_at=?6, reps=reps+1, lapses=lapses+?7, updated_at=?6
         WHERE id=?1 AND deleted_at IS NULL",
        params![id, state_str(state), next.stability, next.difficulty, due, now, lapse],
    )?;
    tx.commit()?;
    get(conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::db::profile;
    use crate::domain::{CardKind, NewCard};
    use crate::engine::fsrs::{CardState, Rating};
    use crate::error::AppError;

    const NOW: i64 = 1_764_000_000;
    const DAY: i64 = 86_400;

    fn qa(front: &str, back: &str, reverse: bool) -> NewCard {
        NewCard {
            kind: CardKind::Qa,
            front: front.into(),
            back: Some(back.into()),
            reverse,
            deck: None,
        }
    }
    fn exposure(front: &str) -> NewCard {
        NewCard {
            kind: CardKind::Exposure,
            front: front.into(),
            back: None,
            reverse: false,
            deck: None,
        }
    }

    #[test]
    fn again_returns_after_ten_minutes() {
        const AGAIN: i64 = 10 * 60;
        let c = db::open_in_memory().unwrap();
        let id = create(&c, exposure("not"), NOW).unwrap().remove(0).id;
        let a = apply_review(&c, &id, Rating::Again, NOW).unwrap();
        assert_eq!(a.due_at, Some(NOW + AGAIN));
        assert!(due_review(&c, NOW + AGAIN - 1, 5, None).unwrap().is_empty());
        assert_eq!(due_review(&c, NOW + AGAIN, 5, None).unwrap().len(), 1);
        let g = apply_review(&c, &id, Rating::Good, NOW + AGAIN).unwrap();
        assert!(g.due_at.unwrap() >= NOW + AGAIN + DAY);
    }

    #[test]
    fn create_qa_and_exposure() {
        let c = db::open_in_memory().unwrap();
        let a = create(&c, qa(" apple ", " elma ", false), NOW).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!(
            (a[0].front.as_str(), a[0].back.as_deref()),
            ("apple", Some("elma"))
        );
        assert_eq!(a[0].state, CardState::New);
        assert_eq!(a[0].deck, "Genel");
        let e = create(&c, exposure("E = mc²"), NOW).unwrap();
        assert_eq!(e[0].kind, CardKind::Exposure);
        assert_eq!(e[0].back, None);
        assert_eq!(list(&c, None).unwrap().len(), 2);
        assert_eq!(list(&c, Some("elm")).unwrap().len(), 1);
    }

    #[test]
    fn blank_front_rejected() {
        let c = db::open_in_memory().unwrap();
        assert!(matches!(
            create(&c, exposure("  "), NOW),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            create(&c, qa("a", " ", false), NOW),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn reverse_pair_created_and_deleted_together() {
        let c = db::open_in_memory().unwrap();
        let pair = create(&c, qa("book", "kitap", true), NOW).unwrap();
        assert_eq!(pair.len(), 2);
        assert_eq!(pair[1].front, "kitap");
        assert_eq!(pair[1].back.as_deref(), Some("book"));
        assert!(pair[0].pair_id.is_some() && pair[0].pair_id == pair[1].pair_id);
        apply_review(&c, &pair[0].id, Rating::Good, NOW).unwrap();
        assert_eq!(get(&c, &pair[1].id).unwrap().state, CardState::New);
        soft_delete(&c, &pair[1].id, NOW).unwrap();
        assert!(list(&c, None).unwrap().is_empty());
    }

    #[test]
    fn apply_review_new_good_schedules_days_ahead() {
        let c = db::open_in_memory().unwrap();
        let card = create(&c, qa("a", "b", false), NOW).unwrap().remove(0);
        let r = apply_review(&c, &card.id, Rating::Good, NOW).unwrap();
        assert_eq!(r.state, CardState::Review);
        assert_eq!(r.reps, 1);
        assert!(r.due_at.unwrap() >= NOW + DAY);
        assert_eq!(r.last_review_at, Some(NOW));
        assert!(r.stability.is_some() && r.difficulty.is_some());
    }

    #[test]
    fn apply_review_again_on_review_card_is_lapse() {
        let c = db::open_in_memory().unwrap();
        let card = create(&c, qa("a", "b", false), NOW).unwrap().remove(0);
        apply_review(&c, &card.id, Rating::Good, NOW).unwrap();
        let later = NOW + 4 * DAY;
        let r = apply_review(&c, &card.id, Rating::Again, later).unwrap();
        assert_eq!(r.state, CardState::Relearning);
        assert_eq!(r.lapses, 1);
        assert_eq!(r.due_at, Some(later + 10 * 60));
    }

    #[test]
    fn due_cards_capped_and_most_overdue_first() {
        let c = db::open_in_memory().unwrap();
        let mut ids = vec![];
        for i in 0..300 {
            let card = create(&c, qa(&format!("q{i}"), "a", false), NOW)
                .unwrap()
                .remove(0);
            apply_review(
                &c,
                &card.id,
                Rating::Good,
                NOW - 400 * DAY + i64::from(i) * 60,
            )
            .unwrap();
            ids.push(card.id);
        }
        let due = due_review(&c, NOW, 5, None).unwrap();
        assert_eq!(due.len(), 5);
        assert_eq!(due[0].id, ids[0]);
        assert!(due.windows(2).all(|w| w[0].due_at <= w[1].due_at));
    }

    #[test]
    fn new_cards_today_counts_awake_day() {
        let c = db::open_in_memory().unwrap();
        let wake = NOW;
        for i in 0..4 {
            let card = create(&c, qa(&format!("n{i}"), "x", false), NOW - 2 * DAY)
                .unwrap()
                .remove(0);
            let when = if i == 0 {
                wake - 3600
            } else {
                wake + 60 * i64::from(i)
            };
            apply_review(&c, &card.id, Rating::Again, when).unwrap();
            apply_review(&c, &card.id, Rating::Good, when + 120).unwrap();
        }
        assert_eq!(new_introduced_since(&c, wake).unwrap(), 3);
        create(&c, qa("fresh", "x", false), NOW).unwrap();
        let k = counts(&c, NOW + 3 * DAY, wake + 3 * DAY, 15, None).unwrap();
        assert_eq!(k.total, 5);
        assert_eq!(k.new_available, 1);
        assert_eq!(k.due, 4);
        assert_eq!(new_cards(&c, 10, None).unwrap().len(), 1);
    }

    #[test]
    fn new_available_respects_daily_limit() {
        let c = db::open_in_memory().unwrap();
        for i in 0..20 {
            create(&c, qa(&format!("n{i}"), "x", false), NOW).unwrap();
        }
        assert_eq!(
            counts(&c, NOW, NOW - 100, 15, None).unwrap().new_available,
            15
        );
        let first = new_cards(&c, 1, None).unwrap().remove(0);
        apply_review(&c, &first.id, Rating::Good, NOW).unwrap();
        assert_eq!(
            counts(&c, NOW, NOW - 100, 15, None).unwrap().new_available,
            14
        );
    }

    #[test]
    fn create_many_is_atomic_and_counts() {
        let c = db::open_in_memory().unwrap();
        let n = create_many(&c, vec![qa("a", "b", true), exposure("c")], NOW).unwrap();
        assert_eq!(n, 3);
        let bad = create_many(&c, vec![qa("x", "y", false), exposure(" ")], NOW);
        assert!(bad.is_err());
        assert_eq!(list(&c, None).unwrap().len(), 3);
    }

    #[test]
    fn update_text_changes_kind_by_back() {
        let c = db::open_in_memory().unwrap();
        let card = create(&c, exposure("x"), NOW).unwrap().remove(0);
        let u = update_text(&c, &card.id, "x", Some("y"), NOW + 1).unwrap();
        assert_eq!(u.kind, CardKind::Qa);
        assert_eq!(u.back.as_deref(), Some("y"));
    }

    #[test]
    fn settings_defaults_include_cards() {
        let c = db::open_in_memory().unwrap();
        c.execute(
            "INSERT INTO settings (key, value) VALUES ('settings', '{\"intensity\":\"calm\",\"soundEnabled\":true,\"quietUntil\":null}')",
            [],
        )
        .unwrap();
        let s = profile::get_settings(&c).unwrap();
        assert_eq!(s.new_per_day, 15);
    }

    #[test]
    fn missing_card_not_found() {
        let c = db::open_in_memory().unwrap();
        assert!(matches!(
            apply_review(&c, "yok", Rating::Good, NOW),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn siblings_never_share_a_session() {
        let c = db::open_in_memory().unwrap();
        create(&c, qa("book", "kitap", true), NOW).unwrap();
        create(&c, qa("pen", "kalem", true), NOW + 1).unwrap();
        create(&c, qa("cup", "fincan", false), NOW + 2).unwrap();
        let picked = bury_siblings(new_cards(&c, 50, None).unwrap(), 5);
        let pairs: Vec<_> = picked.iter().filter_map(|k| k.pair_id.clone()).collect();
        let mut uniq = pairs.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(pairs.len(), uniq.len());
        assert_eq!(picked.len(), 3);
        assert_eq!(bury_siblings(new_cards(&c, 50, None).unwrap(), 2).len(), 2);
    }

    #[test]
    fn create_many_leaves_connection_in_autocommit() {
        let c = db::open_in_memory().unwrap();
        create_many(&c, vec![qa("a", "b", false)], NOW).unwrap();
        assert!(c.is_autocommit());
        assert!(create_many(&c, vec![qa("x", "y", false), exposure(" ")], NOW).is_err());
        assert!(c.is_autocommit());
        assert_eq!(list(&c, None).unwrap().len(), 1);
    }

    #[test]
    fn forgotten_cards_are_separate_and_come_first() {
        let c = db::open_in_memory().unwrap();
        let old = create(&c, qa("eski", "b", false), NOW).unwrap().remove(0);
        apply_review(&c, &old.id, Rating::Good, NOW).unwrap(); // 3 gün sonra
        let now = NOW + 10 * DAY;
        let lost = create(&c, qa("unutulan", "b", false), now)
            .unwrap()
            .remove(0);
        apply_review(&c, &lost.id, Rating::Again, now).unwrap();
        let hard = create(&c, qa("zor", "b", false), now).unwrap().remove(0);
        apply_review(&c, &hard.id, Rating::Hard, now).unwrap(); // 1 gün: kısa tekrar sayılmaz

        assert_eq!(relearn_count(&c, now + 9 * 60).unwrap(), 0);
        assert_eq!(relearn_count(&c, now + 10 * 60).unwrap(), 1);
        assert_eq!(relearn_due(&c, now + 10 * 60, 5).unwrap()[0].id, lost.id);
        assert_eq!(relearn_count(&c, now + 2 * DAY).unwrap(), 1);
        // Oturumda günlerdir gecikmiş karttan önce gelir
        let due = due_review(&c, now + 10 * 60, 5, None).unwrap();
        assert_eq!(due[0].id, lost.id);
        assert_eq!(due[1].id, old.id);
    }

    #[test]
    fn editing_keeps_progress_and_updates_the_mirror() {
        let c = db::open_in_memory().unwrap();
        let v = create(&c, qa("apple", "elma", true), NOW).unwrap();
        apply_review(&c, &v[0].id, Rating::Good, NOW).unwrap();
        let up = update_text(&c, &v[0].id, " apple ", Some("elma (meyve)"), NOW + 1).unwrap();
        assert_eq!(
            (up.front.as_str(), up.back.as_deref()),
            ("apple", Some("elma (meyve)"))
        );
        assert_eq!(up.reps, 1);
        assert!(up.due_at.is_some());
        let mirror = get(&c, &v[1].id).unwrap();
        assert_eq!(mirror.front, "elma (meyve)");
        assert_eq!(mirror.back.as_deref(), Some("apple"));
        assert!(update_text(&c, &v[0].id, "  ", Some("x"), NOW).is_err());
    }

    #[test]
    fn removing_the_answer_unlinks_the_mirror() {
        let c = db::open_in_memory().unwrap();
        let v = create(&c, qa("apple", "elma", true), NOW).unwrap();
        let a = update_text(&c, &v[0].id, "apple", Some("  "), NOW + 1).unwrap();
        assert_eq!(a.kind, CardKind::Exposure);
        assert_eq!(a.pair_id, None);
        let b = get(&c, &v[1].id).unwrap();
        assert_eq!(
            (b.front.as_str(), b.back.as_deref()),
            ("elma", Some("apple"))
        );
        assert_eq!(b.pair_id, None);
        // Artık ayrı kartlar: biri silinince öbürü kalır
        soft_delete(&c, &a.id, NOW + 2).unwrap();
        assert!(get(&c, &b.id).is_ok());
    }
}
