//! Tekrarlayan hatırlatıcı deposu.

use chrono::{Duration, NaiveDate, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};
use uuid::Uuid;

use crate::clock::LocalClock;
use crate::domain::{NewReminder, Reminder, ReminderPatch};
use crate::engine::recurrence::{Rule, next_after, validate};
use crate::error::{AppError, AppResult};

const MAX_TITLE: usize = 120;
const GOAL_HOLD_SECS: i64 = 2 * 3600;
const COLS: &str = "id, title, rule_json, flex_min, paused, next_fire_at, snoozed_until, skipped_day, created_at, updated_at";

fn row_to_reminder(r: &Row) -> rusqlite::Result<Reminder> {
    let rule_json: String = r.get(2)?;
    let rule = serde_json::from_str(&rule_json).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(Reminder {
        id: r.get(0)?,
        title: r.get(1)?,
        rule,
        flex_min: r.get(3)?,
        paused: r.get::<_, i64>(4)? != 0,
        next_fire_at: r.get(5)?,
        snoozed_until: r.get(6)?,
        skipped_day: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}

fn clean_title(raw: &str) -> AppResult<String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(AppError::Validation("title".into()));
    }
    Ok(t.chars().take(MAX_TITLE).collect())
}

fn rule_json(rule: &Rule) -> AppResult<String> {
    serde_json::to_string(rule).map_err(|e| AppError::Other(e.to_string()))
}

/// Tek seferlik hatırlatıcı geçmiş bir ana kurulamaz.
fn require_upcoming(rule: &Rule, next: Option<i64>) -> AppResult<()> {
    if matches!(rule, Rule::Once { .. }) && next.is_none() {
        return Err(AppError::Validation("rule: once in the past".into()));
    }
    Ok(())
}

/// `after` yerel anından sonraki ilk oluşum (unix). Goal kuralında None.
fn next_fire(rule: &Rule, after: NaiveDateTime, clk: &dyn LocalClock) -> Option<i64> {
    next_after(rule, after).map(|t| clk.to_unix(t))
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Reminder> {
    conn.query_row(
        &format!("SELECT {COLS} FROM reminders WHERE id = ?1 AND deleted_at IS NULL"),
        [id],
        row_to_reminder,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound(id.to_string()))
}

fn exec_on(conn: &Connection, id: &str, sql: &str, p: &[&dyn ToSql]) -> AppResult<Reminder> {
    if conn.execute(sql, p)? == 0 {
        return Err(AppError::NotFound(id.to_string()));
    }
    get(conn, id)
}

fn query(conn: &Connection, where_sql: &str, p: &[&dyn ToSql]) -> AppResult<Vec<Reminder>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM reminders WHERE deleted_at IS NULL AND {where_sql}"
    ))?;
    let rows = stmt.query_map(p, row_to_reminder)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn create(
    conn: &Connection,
    input: NewReminder,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<Reminder> {
    let title = clean_title(&input.title)?;
    validate(&input.rule)?;
    let id = Uuid::now_v7().to_string();
    let next = next_fire(&input.rule, clk.to_local(now), clk);
    require_upcoming(&input.rule, next)?;
    conn.execute(
        "INSERT INTO reminders (id, title, rule_json, flex_min, next_fire_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, title, rule_json(&input.rule)?, input.flex_min, next, now],
    )?;
    get(conn, &id)
}

pub fn update(
    conn: &Connection,
    id: &str,
    patch: ReminderPatch,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<Reminder> {
    let mut r = get(conn, id)?;
    if let Some(t) = patch.title {
        r.title = clean_title(&t)?;
    }
    if let Some(f) = patch.flex_min {
        r.flex_min = f;
    }
    if let Some(rule) = patch.rule {
        validate(&rule)?;
        r.next_fire_at = next_fire(&rule, clk.to_local(now), clk);
        require_upcoming(&rule, r.next_fire_at)?;
        r.rule = rule;
        r.snoozed_until = None;
    }
    exec_on(
        conn,
        id,
        "UPDATE reminders SET title=?2, rule_json=?3, flex_min=?4, next_fire_at=?5, snoozed_until=?6, updated_at=?7 WHERE id=?1 AND deleted_at IS NULL",
        &[
            &id,
            &r.title,
            &rule_json(&r.rule)?,
            &r.flex_min,
            &r.next_fire_at,
            &r.snoozed_until,
            &now,
        ],
    )
}

/// Devam ettirilince bir sonraki oluşum şimdiden itibaren yeniden hesaplanır (duraklatma süresince birikenler atılır).
pub fn set_paused(
    conn: &Connection,
    id: &str,
    paused: bool,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<Reminder> {
    let r = get(conn, id)?;
    let next = if paused {
        r.next_fire_at
    } else {
        next_fire(&r.rule, clk.to_local(now), clk)
    };
    exec_on(
        conn,
        id,
        "UPDATE reminders SET paused=?2, next_fire_at=?3, snoozed_until=NULL, updated_at=?4 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &i64::from(paused), &next, &now],
    )
}

pub fn soft_delete(conn: &Connection, id: &str, now: i64) -> AppResult<()> {
    if conn.execute(
        "UPDATE reminders SET deleted_at=?2, updated_at=?2 WHERE id=?1 AND deleted_at IS NULL",
        params![id, now],
    )? == 0
    {
        return Err(AppError::NotFound(id.to_string()));
    }
    Ok(())
}

pub fn list(conn: &Connection) -> AppResult<Vec<Reminder>> {
    query(
        conn,
        "1=1 ORDER BY paused, next_fire_at IS NULL, next_fire_at, created_at",
        &[],
    )
}

/// Gösterilmesi gereken takvimli hatırlatıcılar (Goal hariç), en erkeni önce:
/// zamanı gelmiş ve ertelenmemiş olanlar + ertelemesi bitmiş olanlar.
pub fn due(conn: &Connection, now: i64) -> AppResult<Vec<Reminder>> {
    query(
        conn,
        "paused=0 AND rule_json NOT LIKE '%\"type\":\"goal\"%' AND (
           (next_fire_at IS NOT NULL AND next_fire_at <= ?1 AND (snoozed_until IS NULL OR snoozed_until <= ?1))
           OR (snoozed_until IS NOT NULL AND snoozed_until <= ?1)
         ) ORDER BY COALESCE(snoozed_until, next_fire_at)",
        &[&now],
    )
}

/// Pop-up/bildirim gösterildiğinde çağrılır.
/// - Goal: 2 saat bekletilir (eylem gelmezse tekrar sorulmaz; eylem bunu ezer).
/// - Zamanı gelmiş oluşum: bir sonrakine ilerletilir.
/// - Ertelemeden dönen gösterim: sadece erteleme temizlenir, oluşum atlanmaz.
pub fn mark_shown(
    conn: &Connection,
    id: &str,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<Reminder> {
    let r = get(conn, id)?;
    if matches!(r.rule, Rule::Goal { .. }) {
        return snooze(conn, id, now + GOAL_HOLD_SECS, now);
    }
    if r.next_fire_at.is_some_and(|f| f <= now) {
        return mark_fired(conn, id, clk, now);
    }
    exec_on(
        conn,
        id,
        "UPDATE reminders SET snoozed_until=NULL, updated_at=?2 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &now],
    )
}

/// Etkin "haftada N kez" hedefleri.
pub fn active_goals(conn: &Connection) -> AppResult<Vec<Reminder>> {
    Ok(query(conn, "paused=0 ORDER BY created_at", &[])?
        .into_iter()
        .filter(|r| matches!(r.rule, Rule::Goal { .. }))
        .collect())
}

/// Gösterildikten sonra: bir sonraki oluşum, şimdiden ve eski planlanan andan sonraki ilk oluşumdur (kaçırılanlar birikmez).
pub fn mark_fired(
    conn: &Connection,
    id: &str,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<Reminder> {
    let r = get(conn, id)?;
    let after = clk.to_local(r.next_fire_at.map_or(now, |f| f.max(now)));
    let next = next_fire(&r.rule, after, clk);
    exec_on(
        conn,
        id,
        "UPDATE reminders SET next_fire_at=?2, snoozed_until=NULL, updated_at=?3 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &next, &now],
    )
}

/// Geri yüklemeden sonra: zamanı geçmiş oluşumlar gösterilmeden sonraki zamanına ilerler, bekleyen ertelemeler silinir.
pub fn skip_missed(conn: &Connection, clk: &dyn LocalClock, now: i64) -> AppResult<()> {
    for r in list(conn)? {
        if r.next_fire_at.is_some_and(|f| f <= now) {
            mark_fired(conn, &r.id, clk, now)?;
        } else if r.snoozed_until.is_some_and(|s| s <= now) {
            exec_on(
                conn,
                &r.id,
                "UPDATE reminders SET snoozed_until=NULL, updated_at=?2 WHERE id=?1 AND deleted_at IS NULL",
                &[&r.id, &now],
            )?;
        }
    }
    Ok(())
}

/// "Tamam" sonrası: pop-up açıkken sonraki oluşumun vakti geçtiyse ilerletir (aynı hatırlatıcı hemen tekrar çıkmasın).
pub fn advance_if_past(
    conn: &Connection,
    id: &str,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<Reminder> {
    let r = get(conn, id)?;
    if r.next_fire_at.is_some_and(|f| f <= now) {
        mark_fired(conn, id, clk, now)
    } else {
        Ok(r)
    }
}

pub fn snooze(conn: &Connection, id: &str, until: i64, now: i64) -> AppResult<Reminder> {
    exec_on(
        conn,
        id,
        "UPDATE reminders SET snoozed_until=?2, updated_at=?3 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &until, &now],
    )
}

/// "Bugünlük atla": bugün işaretlenir, takvimli kurallarda sonraki oluşum yarının uyanık gününden itibaren aranır.
pub fn skip_today(
    conn: &Connection,
    id: &str,
    today: NaiveDate,
    next_day_start: NaiveDateTime,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<Reminder> {
    let r = get(conn, id)?;
    let next = next_fire(&r.rule, next_day_start - Duration::minutes(1), clk);
    let day = today.format("%Y-%m-%d").to_string();
    exec_on(
        conn,
        id,
        "UPDATE reminders SET skipped_day=?2, next_fire_at=?3, snoozed_until=NULL, updated_at=?4 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &day, &next, &now],
    )
}

/// `since`'ten bu yana "Tamam" denmiş gösterim sayısı (hedef sayımı için).
pub fn goal_done_since(conn: &Connection, id: &str, since: i64) -> AppResult<u8> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM nudges WHERE kind='reminder' AND ref_id=?1 AND action='done' AND action_at >= ?2 AND deleted_at IS NULL",
        params![id, since],
        |r| r.get(0),
    )?;
    Ok(u8::try_from(n).unwrap_or(u8::MAX))
}

/// En son "Tamam" denme anı.
pub fn goal_last_done(conn: &Connection, id: &str) -> AppResult<Option<i64>> {
    Ok(conn.query_row(
        "SELECT MAX(action_at) FROM nudges WHERE kind='reminder' AND ref_id=?1 AND action='done' AND deleted_at IS NULL",
        params![id],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::UtcClock;
    use crate::db;
    use crate::db::profile;
    use crate::domain::NewReminder;
    use crate::engine::recurrence::Rule;
    use crate::error::AppError;
    use chrono::{NaiveDate, NaiveDateTime};

    fn u(s: &str) -> i64 {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M")
            .unwrap()
            .and_utc()
            .timestamp()
    }
    fn daily_22() -> NewReminder {
        NewReminder {
            title: " İlaç ".into(),
            rule: Rule::Weekly {
                days: 0x7F,
                times: vec![22 * 60],
            },
            flex_min: None,
        }
    }

    fn tonight_21() -> NewReminder {
        NewReminder {
            title: "Çöpü çıkar".into(),
            rule: Rule::Once {
                year: 2026,
                month: 11,
                day: 26,
                time: 21 * 60,
            },
            flex_min: None,
        }
    }

    #[test]
    fn once_reminder_fires_once_then_finishes() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, tonight_21(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        assert_eq!(r.next_fire_at, Some(u("2026-11-26 21:00")));
        assert_eq!(due(&c, u("2026-11-26 21:00")).unwrap().len(), 1);
        let f = mark_shown(&c, &r.id, &UtcClock, u("2026-11-26 21:00")).unwrap();
        assert_eq!(f.next_fire_at, None);
        assert!(due(&c, u("2026-11-27 21:00")).unwrap().is_empty());
        // Ertelenirse bir kez daha gelir, sonra biter
        snooze(&c, &r.id, u("2026-11-26 21:10"), u("2026-11-26 21:00")).unwrap();
        assert_eq!(due(&c, u("2026-11-26 21:10")).unwrap().len(), 1);
        mark_shown(&c, &r.id, &UtcClock, u("2026-11-26 21:10")).unwrap();
        assert!(due(&c, u("2026-11-26 23:00")).unwrap().is_empty());
    }

    #[test]
    fn once_reminder_in_the_past_is_rejected() {
        let c = db::open_in_memory().unwrap();
        assert!(create(&c, tonight_21(), &UtcClock, u("2026-11-26 21:00")).is_err());
        assert!(list(&c).unwrap().is_empty());
    }

    #[test]
    fn create_computes_next_fire() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        assert_eq!(r.title, "İlaç");
        assert_eq!(r.next_fire_at, Some(u("2026-11-26 22:00")));
        assert!(!r.paused);
        assert_eq!(list(&c).unwrap().len(), 1);
    }

    #[test]
    fn invalid_rule_rejected() {
        let c = db::open_in_memory().unwrap();
        let bad = NewReminder {
            title: "x".into(),
            rule: Rule::Weekly {
                days: 0,
                times: vec![60],
            },
            flex_min: None,
        };
        assert!(matches!(
            create(&c, bad, &UtcClock, u("2026-11-26 10:00")),
            Err(AppError::Validation(_))
        ));
        let blank = NewReminder {
            title: "  ".into(),
            ..daily_22()
        };
        assert!(matches!(
            create(&c, blank, &UtcClock, u("2026-11-26 10:00")),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn due_and_mark_fired_advance() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        assert!(due(&c, u("2026-11-26 21:59")).unwrap().is_empty());
        assert_eq!(due(&c, u("2026-11-26 22:01")).unwrap().len(), 1);
        let f = mark_fired(&c, &r.id, &UtcClock, u("2026-11-26 22:01")).unwrap();
        assert_eq!(f.next_fire_at, Some(u("2026-11-27 22:00")));
        assert!(due(&c, u("2026-11-26 22:02")).unwrap().is_empty());
    }

    #[test]
    fn mark_fired_after_long_absence_skips_to_future() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        let f = mark_fired(&c, &r.id, &UtcClock, u("2026-11-29 09:00")).unwrap();
        assert_eq!(f.next_fire_at, Some(u("2026-11-29 22:00")));
    }

    #[test]
    fn paused_reminder_not_due() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        set_paused(&c, &r.id, true, &UtcClock, u("2026-11-26 11:00")).unwrap();
        assert!(due(&c, u("2026-11-26 23:00")).unwrap().is_empty());
        let resumed = set_paused(&c, &r.id, false, &UtcClock, u("2026-11-27 23:00")).unwrap();
        assert_eq!(resumed.next_fire_at, Some(u("2026-11-28 22:00")));
    }

    #[test]
    fn snooze_hides_until() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        snooze(&c, &r.id, u("2026-11-26 22:10"), u("2026-11-26 22:01")).unwrap();
        assert!(due(&c, u("2026-11-26 22:05")).unwrap().is_empty());
        assert_eq!(due(&c, u("2026-11-26 22:10")).unwrap().len(), 1);
    }

    #[test]
    fn skip_today_moves_to_tomorrow() {
        let c = db::open_in_memory().unwrap();
        let every_hour = NewReminder {
            title: "Su".into(),
            rule: Rule::Interval {
                every_min: 60,
                from_min: 9 * 60,
                to_min: 22 * 60,
                days: 0x7F,
            },
            flex_min: Some(10),
        };
        let r = create(&c, every_hour, &UtcClock, u("2026-11-26 10:30")).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let next_day = NaiveDateTime::parse_from_str("2026-11-27 07:00", "%Y-%m-%d %H:%M").unwrap();
        let s = skip_today(&c, &r.id, today, next_day, &UtcClock, u("2026-11-26 10:31")).unwrap();
        assert_eq!(s.skipped_day.as_deref(), Some("2026-11-26"));
        assert_eq!(s.next_fire_at, Some(u("2026-11-27 09:00")));
        assert_eq!(s.flex_min, Some(10));
    }

    #[test]
    fn update_rule_recomputes_next_fire() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        let patch = ReminderPatch {
            rule: Some(Rule::Weekly {
                days: 0x7F,
                times: vec![12 * 60],
            }),
            ..Default::default()
        };
        let up = update(&c, &r.id, patch, &UtcClock, u("2026-11-26 10:00")).unwrap();
        assert_eq!(up.next_fire_at, Some(u("2026-11-26 12:00")));
    }

    #[test]
    fn goals_listed_separately_and_counted_this_week_only() {
        let c = db::open_in_memory().unwrap();
        let g = create(
            &c,
            NewReminder {
                title: "Spor".into(),
                rule: Rule::Goal { per_week: 3 },
                flex_min: None,
            },
            &UtcClock,
            u("2026-11-26 10:00"),
        )
        .unwrap();
        assert_eq!(g.next_fire_at, None);
        assert!(due(&c, u("2026-11-30 10:00")).unwrap().is_empty());
        assert_eq!(active_goals(&c).unwrap().len(), 1);
        let old = profile::log_nudge_shown(&c, "reminder", &g.id, u("2026-11-25 18:00")).unwrap();
        profile::log_nudge_action(&c, &old, "done", u("2026-11-25 18:01")).unwrap();
        let n1 = profile::log_nudge_shown(&c, "reminder", &g.id, u("2026-11-30 18:00")).unwrap();
        profile::log_nudge_action(&c, &n1, "done", u("2026-11-30 18:01")).unwrap();
        let n2 = profile::log_nudge_shown(&c, "reminder", &g.id, u("2026-12-01 18:00")).unwrap();
        profile::log_nudge_action(&c, &n2, "snooze", u("2026-12-01 18:01")).unwrap();
        assert_eq!(
            goal_done_since(&c, &g.id, u("2026-11-30 00:00")).unwrap(),
            1
        );
        assert_eq!(
            goal_last_done(&c, &g.id).unwrap(),
            Some(u("2026-11-30 18:01"))
        );
    }

    #[test]
    fn snoozed_after_fire_reappears_without_skipping_an_occurrence() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        let shown = mark_shown(&c, &r.id, &UtcClock, u("2026-11-26 22:00")).unwrap();
        assert_eq!(shown.next_fire_at, Some(u("2026-11-27 22:00")));
        snooze(&c, &r.id, u("2026-11-26 22:05"), u("2026-11-26 22:00")).unwrap();
        assert!(due(&c, u("2026-11-26 22:04")).unwrap().is_empty());
        assert_eq!(due(&c, u("2026-11-26 22:05")).unwrap().len(), 1);
        let again = mark_shown(&c, &r.id, &UtcClock, u("2026-11-26 22:05")).unwrap();
        assert_eq!(again.next_fire_at, Some(u("2026-11-27 22:00")));
        assert_eq!(again.snoozed_until, None);
        assert!(due(&c, u("2026-11-26 22:06")).unwrap().is_empty());
    }

    #[test]
    fn mark_shown_on_goal_holds_it_for_two_hours() {
        let c = db::open_in_memory().unwrap();
        let g = create(
            &c,
            NewReminder {
                title: "Spor".into(),
                rule: Rule::Goal { per_week: 3 },
                flex_min: None,
            },
            &UtcClock,
            u("2026-11-30 10:00"),
        )
        .unwrap();
        let s = mark_shown(&c, &g.id, &UtcClock, u("2026-11-30 18:00")).unwrap();
        assert_eq!(s.snoozed_until, Some(u("2026-11-30 20:00")));
    }

    #[test]
    fn missing_reminder_not_found() {
        let c = db::open_in_memory().unwrap();
        assert!(matches!(
            mark_fired(&c, "yok", &UtcClock, 0),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            soft_delete(&c, "yok", 0),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn deleted_reminder_disappears() {
        let c = db::open_in_memory().unwrap();
        let r = create(&c, daily_22(), &UtcClock, u("2026-11-26 10:00")).unwrap();
        soft_delete(&c, &r.id, u("2026-11-26 11:00")).unwrap();
        assert!(list(&c).unwrap().is_empty());
        assert!(due(&c, u("2026-11-27 23:00")).unwrap().is_empty());
        assert!(matches!(get(&c, &r.id), Err(AppError::NotFound(_))));
    }

    #[test]
    fn done_after_next_occurrence_passed_advances() {
        let c = db::open_in_memory().unwrap();
        let every5 = NewReminder {
            title: "Su".into(),
            rule: Rule::Interval {
                every_min: 5,
                from_min: 0,
                to_min: 0,
                days: 0x7F,
            },
            flex_min: None,
        };
        let r = create(&c, every5, &UtcClock, u("2026-11-26 09:59")).unwrap();
        mark_shown(&c, &r.id, &UtcClock, u("2026-11-26 10:00")).unwrap();
        let a = advance_if_past(&c, &r.id, &UtcClock, u("2026-11-26 10:12")).unwrap();
        assert_eq!(a.next_fire_at, Some(u("2026-11-26 10:15")));
        assert!(due(&c, u("2026-11-26 10:12")).unwrap().is_empty());
        let same = advance_if_past(&c, &r.id, &UtcClock, u("2026-11-26 10:13")).unwrap();
        assert_eq!(same.next_fire_at, Some(u("2026-11-26 10:15")));
    }
}
