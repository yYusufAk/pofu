//! Sabah planı / akşam kapanışı: bugün sorulmalı mı? (Kayıtlar `nudges` tablosunda, kind='ritual'.)

use rusqlite::{Connection, params};

use crate::error::AppResult;

/// Cevapsız kalırsa ya da "Sonra" denirse bu kadar sonra yeniden sorulur.
pub const REASK_SECS: i64 = 30 * 60;
/// Bir günde en fazla bu kadar kez sorulur.
const MAX_ASKS: usize = 3;

pub fn is_due(conn: &Connection, kind: &str, day_start: i64, now: i64) -> AppResult<bool> {
    let mut stmt = conn.prepare(
        "SELECT shown_at, action FROM nudges WHERE kind='ritual' AND ref_id=?1 AND shown_at >= ?2 AND deleted_at IS NULL ORDER BY shown_at DESC",
    )?;
    let rows: Vec<(i64, Option<String>)> = stmt
        .query_map(params![kind, day_start], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let answered = rows
        .iter()
        .any(|(_, a)| matches!(a.as_deref(), Some("done" | "skip")));
    Ok(match rows.first() {
        None => true,
        Some((shown, _)) => !answered && rows.len() < MAX_ASKS && now - shown >= REASK_SECS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::db::profile::{log_nudge_action, log_nudge_shown};

    const T: i64 = 1_795_950_000;

    #[test]
    fn asked_once_a_day_unless_postponed() {
        let c = db::open_in_memory().unwrap();
        let due = |now| is_due(&c, "morning", T, now).unwrap();
        assert!(due(T + 60));
        let n = log_nudge_shown(&c, "ritual", "morning", T + 60).unwrap();
        assert!(!due(T + 120));
        log_nudge_action(&c, &n, "later", T + 130).unwrap();
        assert!(!due(T + 60 + REASK_SECS - 1));
        assert!(due(T + 60 + REASK_SECS));
        let n = log_nudge_shown(&c, "ritual", "morning", T + 2000).unwrap();
        log_nudge_action(&c, &n, "done", T + 2010).unwrap();
        assert!(!due(T + 20_000));
        // Akşam ayrı sayılır; ertesi gün yeniden sorulur
        assert!(is_due(&c, "evening", T, T + 120).unwrap());
        assert!(is_due(&c, "morning", T + 86_400, T + 86_500).unwrap());
    }

    #[test]
    fn gives_up_after_three_unanswered_asks() {
        let c = db::open_in_memory().unwrap();
        for i in 0..3 {
            log_nudge_shown(&c, "ritual", "evening", T + i * REASK_SECS).unwrap();
        }
        assert!(!is_due(&c, "evening", T, T + 10 * REASK_SECS).unwrap());
    }

    #[test]
    fn skip_means_not_today() {
        let c = db::open_in_memory().unwrap();
        let n = log_nudge_shown(&c, "ritual", "evening", T).unwrap();
        log_nudge_action(&c, &n, "skip", T + 5).unwrap();
        assert!(!is_due(&c, "evening", T, T + 2 * REASK_SECS).unwrap());
    }
}
