//! Ezber kategorileri (desteler). Kartlar kategoriyi adıyla taşır; "Genel" her zaman vardır ve silinemez.

use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::Deck;
use crate::error::{AppError, AppResult};

pub const DEFAULT_DECK: &str = "Genel";
const MAX_NAME: usize = 40;

/// Boşlukları toparlar, uzunluğu sınırlar; boş ad geçersizdir.
pub fn clean_name(raw: &str) -> AppResult<String> {
    let name: String = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_NAME)
        .collect();
    if name.is_empty() {
        return Err(AppError::Validation("deck name".into()));
    }
    Ok(name)
}

/// Karşılaştırma anahtarı: büyük/küçük harf ve Türkçe i/ı/İ/I farkı yok sayılır.
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' => 'i',
            c => c,
        })
        .collect::<String>()
        .to_lowercase()
}

/// Aynı adı (büyük/küçük harf farkı gözetmeden) taşıyan kategori varsa onun yazılışı.
fn find(conn: &Connection, name: &str) -> AppResult<Option<String>> {
    let lower = fold(name);
    let mut stmt = conn.prepare("SELECT name FROM decks")?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(names.into_iter().find(|n| fold(n) == lower))
}

/// Kategori yoksa oluşturur; varsa mevcut yazılışını döndürür (içe aktarma ve kart ekleme için).
pub fn ensure(conn: &Connection, raw: Option<&str>, now: i64) -> AppResult<String> {
    let name = match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(r) => clean_name(r)?,
        None => return Ok(DEFAULT_DECK.to_owned()),
    };
    if let Some(existing) = find(conn, &name)? {
        return Ok(existing);
    }
    conn.execute(
        "INSERT INTO decks (name, created_at) VALUES (?1, ?2)",
        params![name, now],
    )?;
    Ok(name)
}

pub fn create(conn: &Connection, raw: &str, now: i64) -> AppResult<String> {
    let name = clean_name(raw)?;
    if find(conn, &name)?.is_some() {
        return Err(AppError::Validation("deck exists".into()));
    }
    ensure(conn, Some(&name), now)
}

pub fn rename(conn: &Connection, old: &str, raw: &str, now: i64) -> AppResult<String> {
    let name = clean_name(raw)?;
    if old == DEFAULT_DECK {
        return Err(AppError::Validation("default deck".into()));
    }
    let exists: Option<String> = conn
        .query_row("SELECT name FROM decks WHERE name=?1", [old], |r| r.get(0))
        .optional()?;
    if exists.is_none() {
        return Err(AppError::NotFound(old.to_owned()));
    }
    if find(conn, &name)?.is_some_and(|n| n != old) {
        return Err(AppError::Validation("deck exists".into()));
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE decks SET name=?2 WHERE name=?1", params![old, name])?;
    tx.execute(
        "UPDATE cards SET deck=?2, updated_at=?3 WHERE deck=?1",
        params![old, name, now],
    )?;
    tx.commit()?;
    Ok(name)
}

/// Kategoriyi siler; içindeki kartlar ilerlemeleri korunarak "Genel"e taşınır.
pub fn delete(conn: &Connection, name: &str, now: i64) -> AppResult<()> {
    if name == DEFAULT_DECK {
        return Err(AppError::Validation("default deck".into()));
    }
    let tx = conn.unchecked_transaction()?;
    let n = tx.execute("DELETE FROM decks WHERE name=?1", [name])?;
    if n == 0 {
        return Err(AppError::NotFound(name.to_owned()));
    }
    tx.execute(
        "UPDATE cards SET deck=?2, updated_at=?3 WHERE deck=?1",
        params![name, DEFAULT_DECK, now],
    )?;
    tx.commit()?;
    Ok(())
}

/// Kategoriler (eklenme sırasıyla) ve her birinde kaç kart olduğu, kaçının şimdi çalışılabilir olduğu.
pub fn list(conn: &Connection, now: i64) -> AppResult<Vec<Deck>> {
    let mut stmt = conn.prepare(
        "SELECT d.name,
                COUNT(c.id),
                COALESCE(SUM(CASE WHEN c.state != 'new' AND c.due_at <= ?1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN c.state = 'new' THEN 1 ELSE 0 END), 0)
         FROM decks d LEFT JOIN cards c ON c.deck = d.name AND c.deleted_at IS NULL
         GROUP BY d.name ORDER BY d.created_at, d.rowid",
    )?;
    let rows = stmt.query_map([now], |r| {
        Ok(Deck {
            name: r.get(0)?,
            total: r.get(1)?,
            due: r.get(2)?,
            fresh: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::db::cards;
    use crate::domain::{CardKind, NewCard};

    const NOW: i64 = 1_764_000_000;

    fn card(front: &str, deck: Option<&str>) -> NewCard {
        NewCard {
            kind: CardKind::Exposure,
            front: front.into(),
            back: None,
            reverse: false,
            deck: deck.map(Into::into),
        }
    }

    fn names(c: &Connection) -> Vec<String> {
        list(c, NOW).unwrap().into_iter().map(|d| d.name).collect()
    }

    #[test]
    fn default_categories_exist() {
        let c = db::open_in_memory().unwrap();
        assert_eq!(names(&c), ["Genel", "İngilizce", "Ders"]);
    }

    #[test]
    fn create_rejects_duplicates_case_insensitively() {
        let c = db::open_in_memory().unwrap();
        assert_eq!(create(&c, "  Biyoloji  ", NOW).unwrap(), "Biyoloji");
        assert!(create(&c, "biyoloji", NOW).is_err());
        assert!(create(&c, "   ", NOW).is_err());
        assert_eq!(names(&c).last().unwrap(), "Biyoloji");
    }

    #[test]
    fn cards_go_to_their_category_and_counts_follow() {
        let c = db::open_in_memory().unwrap();
        cards::create(&c, card("apple", Some("İngilizce")), NOW).unwrap();
        cards::create(&c, card("mitokondri", Some("Biyoloji")), NOW).unwrap();
        cards::create(&c, card("not", None), NOW).unwrap();
        let decks = list(&c, NOW).unwrap();
        let get = |n: &str| decks.iter().find(|d| d.name == n).unwrap().clone();
        assert_eq!(get("İngilizce").total, 1);
        assert_eq!(get("Genel").fresh, 1);
        // Bilinmeyen kategori kart eklerken oluşturulur
        assert_eq!(get("Biyoloji").total, 1);
        // Var olan kategorinin yazılışı korunur
        let k = cards::create(&c, card("pear", Some("ingilizce")), NOW).unwrap();
        assert_eq!(k[0].deck, "İngilizce");
    }

    #[test]
    fn rename_moves_cards_and_default_is_protected() {
        let c = db::open_in_memory().unwrap();
        cards::create(&c, card("x", Some("Ders")), NOW).unwrap();
        assert_eq!(rename(&c, "Ders", "Tarih", NOW).unwrap(), "Tarih");
        assert_eq!(cards::list(&c, None).unwrap()[0].deck, "Tarih");
        assert!(rename(&c, "Tarih", "İngilizce", NOW).is_err());
        assert!(rename(&c, "Genel", "Başka", NOW).is_err());
        assert!(rename(&c, "Yok", "Başka", NOW).is_err());
        // Sadece harf büyüklüğünü değiştirmek serbest
        assert_eq!(rename(&c, "Tarih", "TARİH", NOW).unwrap(), "TARİH");
    }

    #[test]
    fn delete_moves_cards_to_general() {
        let c = db::open_in_memory().unwrap();
        cards::create(&c, card("x", Some("Ders")), NOW).unwrap();
        delete(&c, "Ders", NOW).unwrap();
        assert_eq!(cards::list(&c, None).unwrap()[0].deck, "Genel");
        assert!(!names(&c).contains(&"Ders".to_owned()));
        assert!(delete(&c, "Genel", NOW).is_err());
    }
}
