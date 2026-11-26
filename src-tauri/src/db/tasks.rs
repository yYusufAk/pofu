use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};
use uuid::Uuid;

use crate::domain::{Difficulty, NewTask, Task, TaskPatch, TaskStatus};
use crate::error::{AppError, AppResult};

const MAX_TITLE: usize = 300;
const COLS: &str = "id, title, difficulty, due_at, first_step, why, when_where, status, snooze_count, snoozed_until, started_at, parent_id, created_at, updated_at, completed_at";

fn row_to_task(r: &Row) -> rusqlite::Result<Task> {
    let status: String = r.get(7)?;
    Ok(Task {
        id: r.get(0)?,
        title: r.get(1)?,
        difficulty: Difficulty::from_i64(r.get(2)?),
        due_at: r.get(3)?,
        first_step: r.get(4)?,
        why: r.get(5)?,
        when_where: r.get(6)?,
        status: if status == "done" {
            TaskStatus::Done
        } else {
            TaskStatus::Open
        },
        snooze_count: r.get(8)?,
        snoozed_until: r.get(9)?,
        started_at: r.get(10)?,
        parent_id: r.get(11)?,
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
        completed_at: r.get(14)?,
    })
}

fn clean_title(raw: &str) -> AppResult<String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(AppError::Validation("title".into()));
    }
    Ok(t.chars().take(MAX_TITLE).collect())
}

fn clean_opt(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Task> {
    conn.query_row(
        &format!("SELECT {COLS} FROM tasks WHERE id = ?1 AND deleted_at IS NULL"),
        [id],
        row_to_task,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound(id.to_string()))
}

/// Tek satırı günceller; görev yoksa veya silinmişse NotFound döner.
fn exec_on(conn: &Connection, id: &str, sql: &str, p: &[&dyn ToSql]) -> AppResult<Task> {
    if conn.execute(sql, p)? == 0 {
        return Err(AppError::NotFound(id.to_string()));
    }
    get(conn, id)
}

pub fn create(conn: &Connection, input: NewTask, now: i64) -> AppResult<Task> {
    let title = clean_title(&input.title)?;
    let id = Uuid::now_v7().to_string();
    conn.execute(
        "INSERT INTO tasks (id, title, difficulty, due_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, title, input.difficulty as i64, input.due_at, now],
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, patch: TaskPatch, now: i64) -> AppResult<Task> {
    let mut t = get(conn, id)?;
    if let Some(title) = patch.title {
        t.title = clean_title(&title)?;
    }
    if let Some(d) = patch.difficulty {
        t.difficulty = d;
    }
    if let Some(due) = patch.due_at {
        t.due_at = due;
    }
    if let Some(v) = patch.first_step {
        t.first_step = clean_opt(v);
    }
    if let Some(v) = patch.why {
        t.why = clean_opt(v);
    }
    if let Some(v) = patch.when_where {
        t.when_where = clean_opt(v);
    }
    exec_on(
        conn,
        id,
        "UPDATE tasks SET title=?2, difficulty=?3, due_at=?4, first_step=?5, why=?6, when_where=?7, updated_at=?8 WHERE id=?1 AND deleted_at IS NULL",
        &[
            &id,
            &t.title,
            &(t.difficulty as i64),
            &t.due_at,
            &t.first_step,
            &t.why,
            &t.when_where,
            &now,
        ],
    )
}

pub fn complete(conn: &Connection, id: &str, now: i64) -> AppResult<Task> {
    exec_on(
        conn,
        id,
        "UPDATE tasks SET status='done', completed_at=?2, updated_at=?2 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &now],
    )
}

pub fn reopen(conn: &Connection, id: &str, now: i64) -> AppResult<Task> {
    exec_on(
        conn,
        id,
        "UPDATE tasks SET status='open', completed_at=NULL, updated_at=?2 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &now],
    )
}

pub fn soft_delete(conn: &Connection, id: &str, now: i64) -> AppResult<()> {
    if conn.execute(
        "UPDATE tasks SET deleted_at=?2, updated_at=?2 WHERE id=?1 AND deleted_at IS NULL",
        params![id, now],
    )? == 0
    {
        return Err(AppError::NotFound(id.to_string()));
    }
    Ok(())
}

pub fn snooze(conn: &Connection, id: &str, until: i64, now: i64) -> AppResult<Task> {
    exec_on(
        conn,
        id,
        "UPDATE tasks SET snooze_count=snooze_count+1, snoozed_until=?2, updated_at=?3 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &until, &now],
    )
}

pub fn mark_started(conn: &Connection, id: &str, now: i64) -> AppResult<Task> {
    exec_on(
        conn,
        id,
        "UPDATE tasks SET started_at=?2, updated_at=?2 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &now],
    )
}

pub fn set_first_step(conn: &Connection, id: &str, step: &str, now: i64) -> AppResult<Task> {
    let step = clean_opt(Some(step.to_string()));
    exec_on(
        conn,
        id,
        "UPDATE tasks SET first_step=?2, updated_at=?3 WHERE id=?1 AND deleted_at IS NULL",
        &[&id, &step, &now],
    )
}

fn query(conn: &Connection, where_sql: &str, p: &[&dyn ToSql]) -> AppResult<Vec<Task>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM tasks WHERE deleted_at IS NULL AND {where_sql}"
    ))?;
    let rows = stmt.query_map(p, row_to_task)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn list_open(conn: &Connection) -> AppResult<Vec<Task>> {
    query(
        conn,
        "status='open' ORDER BY due_at IS NULL, due_at, created_at",
        &[],
    )
}

/// Açık görevler ve `day_start`'tan sonra bitenler.
pub fn list_visible(conn: &Connection, day_start: i64) -> AppResult<Vec<Task>> {
    let mut v = list_open(conn)?;
    v.extend(query(
        conn,
        "status='done' AND completed_at >= ?1 ORDER BY completed_at DESC",
        &[&day_start],
    )?);
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::domain::{Difficulty, NewTask, TaskStatus};
    use crate::error::AppError;

    const NOW: i64 = 1_764_000_000;

    fn new(title: &str) -> NewTask {
        NewTask {
            title: title.into(),
            difficulty: Difficulty::Medium,
            due_at: None,
        }
    }

    #[test]
    fn create_trims_and_lists() {
        let c = db::open_in_memory().unwrap();
        let t = create(
            &c,
            NewTask {
                title: "  Rapor yaz ".into(),
                difficulty: Difficulty::Hard,
                due_at: Some(NOW + 3600),
            },
            NOW,
        )
        .unwrap();
        assert_eq!(t.title, "Rapor yaz");
        assert_eq!(t.status, TaskStatus::Open);
        assert_eq!(t.snooze_count, 0);
        assert_eq!(t.difficulty, Difficulty::Hard);
        assert_eq!(t.due_at, Some(NOW + 3600));
        assert_eq!(list_visible(&c, NOW - 100).unwrap().len(), 1);
    }

    #[test]
    fn rejects_blank_title() {
        let c = db::open_in_memory().unwrap();
        assert!(matches!(
            create(&c, new("   "), NOW),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn caps_title_at_300_chars() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new(&"ğ".repeat(500)), NOW).unwrap();
        assert_eq!(t.title.chars().count(), 300);
    }

    #[test]
    fn complete_then_visible_today_only() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Su iç"), NOW).unwrap();
        let done = complete(&c, &t.id, NOW).unwrap();
        assert_eq!(done.status, TaskStatus::Done);
        assert_eq!(done.completed_at, Some(NOW));
        assert_eq!(list_visible(&c, NOW - 100).unwrap().len(), 1);
        assert!(list_visible(&c, NOW + 100).unwrap().is_empty());
        assert!(list_open(&c).unwrap().is_empty());
        let back = reopen(&c, &t.id, NOW + 5).unwrap();
        assert_eq!(back.status, TaskStatus::Open);
        assert_eq!(back.completed_at, None);
    }

    #[test]
    fn soft_delete_hides() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Sil beni"), NOW).unwrap();
        soft_delete(&c, &t.id, NOW).unwrap();
        assert!(list_visible(&c, NOW - 100).unwrap().is_empty());
        assert!(list_open(&c).unwrap().is_empty());
        assert!(matches!(get(&c, &t.id), Err(AppError::NotFound(_))));
    }

    #[test]
    fn snooze_increments_and_sets_until() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Ertele"), NOW).unwrap();
        snooze(&c, &t.id, NOW + 600, NOW).unwrap();
        let s = snooze(&c, &t.id, NOW + 600, NOW).unwrap();
        assert_eq!(s.snooze_count, 2);
        assert_eq!(s.snoozed_until, Some(NOW + 600));
    }

    #[test]
    fn mark_started_and_first_step() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Tez"), NOW).unwrap();
        assert_eq!(mark_started(&c, &t.id, NOW).unwrap().started_at, Some(NOW));
        assert_eq!(
            set_first_step(&c, &t.id, " Dosyayı aç ", NOW)
                .unwrap()
                .first_step
                .as_deref(),
            Some("Dosyayı aç")
        );
    }

    #[test]
    fn update_patch_changes_and_clears_fields() {
        let c = db::open_in_memory().unwrap();
        let t = create(
            &c,
            NewTask {
                title: "A".into(),
                difficulty: Difficulty::Easy,
                due_at: Some(NOW),
            },
            NOW,
        )
        .unwrap();
        let u = update(
            &c,
            &t.id,
            crate::domain::TaskPatch {
                title: Some("B".into()),
                due_at: Some(None),
                ..Default::default()
            },
            NOW + 1,
        )
        .unwrap();
        assert_eq!(u.title, "B");
        assert_eq!(u.due_at, None);
        assert_eq!(u.difficulty, Difficulty::Easy);
        assert_eq!(u.updated_at, NOW + 1);
    }

    #[test]
    fn missing_task_returns_not_found() {
        let c = db::open_in_memory().unwrap();
        assert!(matches!(
            complete(&c, "yok", NOW),
            Err(AppError::NotFound(_))
        ));
    }
}
