//! Odak oturumları deposu. Aynı anda en fazla bir etkin oturum olur (`ended_at IS NULL`).

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use uuid::Uuid;

use crate::engine::focus::{FLOW_CHECK_SECS, FocusSession, Phase};
use crate::error::AppResult;

const COLS: &str = "id, task_id, title, phase, started_at, planned_secs, paused_at, paused_secs";
/// Uygulama kapalıyken süresi bu kadar geçmiş oturum, açılışta sessizce kapatılır.
const STALE_SECS: i64 = 2 * 3600;

fn row(r: &Row) -> rusqlite::Result<FocusSession> {
    let phase: String = r.get(3)?;
    Ok(FocusSession {
        id: r.get(0)?,
        task_id: r.get(1)?,
        title: r.get(2)?,
        phase: if phase == "break" {
            Phase::Break
        } else {
            Phase::Work
        },
        started_at: r.get(4)?,
        planned_secs: r.get(5)?,
        paused_at: r.get(6)?,
        paused_secs: r.get(7)?,
    })
}

pub fn active(conn: &Connection) -> AppResult<Option<FocusSession>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLS} FROM focus_sessions WHERE ended_at IS NULL AND deleted_at IS NULL ORDER BY started_at DESC LIMIT 1"
            ),
            [],
            row,
        )
        .optional()?)
}

/// Yeni oturum başlatır; etkin oturum varsa yerini alır.
pub fn start(
    conn: &Connection,
    task_id: Option<&str>,
    title: &str,
    phase: Phase,
    planned_secs: i64,
    now: i64,
) -> AppResult<FocusSession> {
    let tx = conn.unchecked_transaction()?;
    end_active(&tx, "replaced", now)?;
    let id = Uuid::now_v7().to_string();
    tx.execute(
        "INSERT INTO focus_sessions (id, task_id, title, phase, started_at, planned_secs, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?5, ?5)",
        params![
            id,
            task_id,
            title,
            if phase == Phase::Break { "break" } else { "work" },
            now,
            planned_secs.max(0)
        ],
    )?;
    tx.commit()?;
    Ok(FocusSession {
        id,
        task_id: task_id.map(Into::into),
        title: title.into(),
        phase,
        started_at: now,
        planned_secs: planned_secs.max(0),
        paused_at: None,
        paused_secs: 0,
    })
}

/// Duraklatır ya da devam ettirir; etkin oturum yoksa None.
pub fn toggle_pause(conn: &Connection, now: i64) -> AppResult<Option<FocusSession>> {
    let Some(s) = active(conn)? else {
        return Ok(None);
    };
    match s.paused_at {
        Some(p) => conn.execute(
            "UPDATE focus_sessions SET paused_at=NULL, paused_secs=paused_secs+?2, updated_at=?3 WHERE id=?1",
            params![s.id, (now - p).max(0), now],
        )?,
        None => conn.execute(
            "UPDATE focus_sessions SET paused_at=?2, updated_at=?2 WHERE id=?1",
            params![s.id, now],
        )?,
    };
    active(conn)
}

/// Etkin oturumu bitirir ve döndürür (yoksa None).
pub fn end_active(conn: &Connection, outcome: &str, now: i64) -> AppResult<Option<FocusSession>> {
    let Some(s) = active(conn)? else {
        return Ok(None);
    };
    let pause = s.paused_at.map_or(0, |p| (now - p).max(0));
    conn.execute(
        "UPDATE focus_sessions SET ended_at=?2, outcome=?3, paused_at=NULL, paused_secs=paused_secs+?4, updated_at=?2 WHERE id=?1",
        params![s.id, now, outcome, pause],
    )?;
    Ok(Some(s))
}

/// Açılışta: uygulama kapalıyken çoktan dolmuş oturumu sessizce kapatır (soru sormaz).
pub fn abandon_stale(conn: &Connection, now: i64) -> AppResult<()> {
    if let Some(s) = active(conn)? {
        let since_over = match s.paused_at {
            Some(p) => now - p,
            None => s.elapsed(now) - s.target_secs(),
        };
        if since_over > STALE_SECS {
            end_active(conn, "abandoned", now)?;
        }
    }
    Ok(())
}

/// `since`'ten beri odaklanılan dakika. Süre dolduktan sonra da (+) sayılır, ama en fazla `FLOW_CHECK_SECS` kadar (kullanıcı uzaklaşmış olabilir).
pub fn minutes_since(conn: &Connection, since: i64, now: i64) -> AppResult<u32> {
    let secs: i64 = conn.query_row(
        "SELECT COALESCE(SUM(MAX(0, MIN(COALESCE(ended_at, ?2) - started_at - paused_secs,
                                        CASE WHEN planned_secs > 0 THEN planned_secs + ?3 ELSE ?3 END))), 0)
         FROM focus_sessions WHERE deleted_at IS NULL AND phase='work' AND started_at >= ?1
           AND (outcome IS NULL OR outcome NOT IN ('abandoned', 'corrected'))",
        params![since, now, FLOW_CHECK_SECS],
        |r| r.get(0),
    )?;
    Ok(u32::try_from(secs / 60).unwrap_or(0))
}

/// Çalışılan bir parça: başlangıç, süre (sn), görev. Fazla mesai en fazla `FLOW_CHECK_SECS` sayılır.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkPiece {
    pub start: i64,
    pub secs: i64,
    pub task_id: Option<String>,
    pub title: String,
}

/// `since`'ten beri başlayan çalışma parçaları (mola ve terk edilenler hariç).
pub fn work_pieces(conn: &Connection, since: i64, now: i64) -> AppResult<Vec<WorkPiece>> {
    let mut stmt = conn.prepare(
        "SELECT started_at, MAX(0, MIN(COALESCE(ended_at, ?2) - started_at - paused_secs,
                                       CASE WHEN planned_secs > 0 THEN planned_secs + ?3 ELSE ?3 END)),
                task_id, title
         FROM focus_sessions WHERE deleted_at IS NULL AND phase='work' AND started_at >= ?1
           AND (outcome IS NULL OR outcome NOT IN ('abandoned', 'corrected')) ORDER BY started_at",
    )?;
    let rows = stmt.query_map(params![since, now, FLOW_CHECK_SECS], |r| {
        Ok(WorkPiece {
            start: r.get(0)?,
            secs: r.get(1)?,
            task_id: r.get(2)?,
            title: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Görev başına toplam çalışılan dakika (sayaç + elle girilen).
pub fn minutes_by_task(conn: &Connection, now: i64) -> AppResult<HashMap<String, u32>> {
    let mut m: HashMap<String, i64> = HashMap::new();
    for p in work_pieces(conn, 0, now)? {
        if let Some(id) = p.task_id {
            *m.entry(id).or_default() += p.secs;
        }
    }
    Ok(m.into_iter()
        .map(|(k, v)| (k, u32::try_from(v / 60).unwrap_or(0)))
        .collect())
}

/// Elle girilen süre: "bu iş 40 dakikamı aldı". `end` anında bitmiş bir çalışma olarak kaydedilir.
pub fn log_manual(
    conn: &Connection,
    task_id: &str,
    title: &str,
    minutes: u32,
    end: i64,
) -> AppResult<()> {
    insert_manual(conn, task_id, title, i64::from(minutes) * 60, end)
}

/// Bu işin toplam süresini `minutes` yapar (üstüne eklemez).
/// Önceki elle girişler silinir; sayacın ölçtüğü süre yetiyorsa fark elle eklenir,
/// toplam sayaçtan azsa sayaç oturumları "düzeltildi" sayılır ve süre tek parça yazılır.
pub fn set_task_total(
    conn: &Connection,
    task_id: &str,
    title: &str,
    minutes: u32,
    end: i64,
    now: i64,
) -> AppResult<()> {
    conn.execute(
        "UPDATE focus_sessions SET deleted_at=?2, updated_at=?2
         WHERE task_id=?1 AND outcome='manual' AND deleted_at IS NULL",
        params![task_id, now],
    )?;
    let timer: i64 = work_pieces(conn, 0, now)?
        .iter()
        .filter(|p| p.task_id.as_deref() == Some(task_id))
        .map(|p| p.secs)
        .sum();
    let want = i64::from(minutes) * 60;
    if want >= timer {
        if want > timer {
            insert_manual(conn, task_id, title, want - timer, end)?;
        }
    } else {
        // Süren oturuma dokunulmaz; sadece bitmiş sayaç oturumları.
        conn.execute(
            "UPDATE focus_sessions SET outcome='corrected', updated_at=?2
             WHERE task_id=?1 AND phase='work' AND ended_at IS NOT NULL AND deleted_at IS NULL
               AND (outcome IS NULL OR outcome NOT IN ('abandoned', 'corrected', 'manual'))",
            params![task_id, now],
        )?;
        let left: i64 = work_pieces(conn, 0, now)?
            .iter()
            .filter(|p| p.task_id.as_deref() == Some(task_id))
            .map(|p| p.secs)
            .sum();
        if want > left {
            insert_manual(conn, task_id, title, want - left, end)?;
        }
    }
    Ok(())
}

fn insert_manual(
    conn: &Connection,
    task_id: &str,
    title: &str,
    secs: i64,
    end: i64,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO focus_sessions (id, task_id, title, phase, started_at, planned_secs, ended_at, outcome, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'work', ?4, ?5, ?6, 'manual', ?6, ?6)",
        params![Uuid::now_v7().to_string(), task_id, title, end - secs, secs, end],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const T: i64 = 1_795_950_000;

    #[test]
    fn only_one_session_is_active() {
        let c = db::open_in_memory().unwrap();
        assert_eq!(active(&c).unwrap(), None);
        let a = start(&c, Some("t1"), "Rapor", Phase::Work, 1500, T).unwrap();
        assert_eq!(active(&c).unwrap(), Some(a));
        let b = start(&c, None, "Odak", Phase::Work, 0, T + 60).unwrap();
        assert_eq!(active(&c).unwrap().unwrap().id, b.id);
        end_active(&c, "done", T + 120).unwrap();
        assert_eq!(active(&c).unwrap(), None);
        assert_eq!(end_active(&c, "done", T).unwrap(), None);
    }

    #[test]
    fn pause_and_resume_accumulate() {
        let c = db::open_in_memory().unwrap();
        start(&c, None, "x", Phase::Work, 1500, T).unwrap();
        let p = toggle_pause(&c, T + 100).unwrap().unwrap();
        assert_eq!(p.paused_at, Some(T + 100));
        let r = toggle_pause(&c, T + 400).unwrap().unwrap();
        assert_eq!((r.paused_at, r.paused_secs), (None, 300));
        assert_eq!(r.elapsed(T + 500), 200);
        assert_eq!(
            toggle_pause(&db::open_in_memory().unwrap(), T).unwrap(),
            None
        );
    }

    #[test]
    fn minutes_cap_overtime_and_skip_pauses_breaks_abandoned() {
        let c = db::open_in_memory().unwrap();
        // 25 dk planlandı, 3 saat sonra kapatıldı → 25 dk + en fazla 90 dk fazla mesai
        start(&c, None, "a", Phase::Work, 1500, T).unwrap();
        end_active(&c, "done", T + 3 * 3600).unwrap();
        // 10 dk çalışıp bıraktı (2 dk duraklama hariç)
        start(&c, None, "b", Phase::Work, 1500, T + 20_000).unwrap();
        toggle_pause(&c, T + 20_100).unwrap();
        toggle_pause(&c, T + 20_220).unwrap();
        end_active(&c, "stopped", T + 20_720).unwrap();
        // Mola sayılmaz
        start(&c, None, "m", Phase::Break, 300, T + 30_000).unwrap();
        end_active(&c, "done", T + 30_300).unwrap();
        // Açılışta terk edilmiş sayılan sayılmaz
        start(&c, None, "c", Phase::Work, 1500, T + 40_000).unwrap();
        abandon_stale(&c, T + 40_000 + 1500 + 2 * 3600 + 1).unwrap();
        assert_eq!(active(&c).unwrap(), None);
        assert_eq!(minutes_since(&c, T, T + 50_000).unwrap(), 125);
        // Süren oturum da sayılır
        start(&c, None, "d", Phase::Work, 1500, T + 60_000).unwrap();
        assert_eq!(minutes_since(&c, T + 59_000, T + 60_300).unwrap(), 5);
        assert_eq!(minutes_since(&c, T + 90_000, T + 90_000).unwrap(), 0);
    }

    #[test]
    fn recent_session_survives_a_restart() {
        let c = db::open_in_memory().unwrap();
        start(&c, None, "a", Phase::Work, 1500, T).unwrap();
        abandon_stale(&c, T + 1500 + 3600).unwrap();
        assert!(active(&c).unwrap().is_some());
    }

    #[test]
    fn time_per_task_adds_timer_and_manual_entries() {
        let c = db::open_in_memory().unwrap();
        start(&c, Some("a"), "A", Phase::Work, 1500, T).unwrap();
        end_active(&c, "done", T + 3 * 3600).unwrap(); // 25 dk + en fazla 90 dk fazla mesai
        start(&c, Some("a"), "A", Phase::Break, 300, T + 4 * 3600).unwrap(); // mola sayılmaz
        end_active(&c, "stopped", T + 4 * 3600 + 300).unwrap();
        log_manual(&c, "a", "A", 40, T + 5 * 3600).unwrap();
        start(&c, None, "Odak", Phase::Work, 0, T + 6 * 3600).unwrap();
        let m = minutes_by_task(&c, T + 6 * 3600 + 600).unwrap();
        assert_eq!(m.get("a"), Some(&155));
        assert_eq!(m.len(), 1);
        let p = work_pieces(&c, T, T + 6 * 3600 + 600).unwrap();
        assert_eq!(
            p.iter().map(|x| x.secs).collect::<Vec<_>>(),
            [6900, 2400, 600]
        );
        assert_eq!(p[1].start, T + 5 * 3600 - 2400);
        assert_eq!(minutes_since(&c, T, T + 6 * 3600 + 600).unwrap(), 165);
    }

    #[test]
    fn setting_total_replaces_instead_of_adding() {
        let c = db::open_in_memory().unwrap();
        let mins = |c: &Connection| {
            minutes_by_task(c, T + 9 * 3600)
                .unwrap()
                .get("a")
                .copied()
                .unwrap_or(0)
        };
        log_manual(&c, "a", "A", 30, T).unwrap();
        set_task_total(&c, "a", "A", 60, T, T + 100).unwrap();
        assert_eq!(mins(&c), 60);
        set_task_total(&c, "a", "A", 45, T, T + 200).unwrap();
        assert_eq!(mins(&c), 45);
        // Sayaçla 20 dk + elle: toplam 50 olunca fark 30 elle yazılır
        start(&c, Some("a"), "A", Phase::Work, 1500, T + 3600).unwrap();
        end_active(&c, "done", T + 3600 + 1200).unwrap();
        set_task_total(&c, "a", "A", 50, T, T + 2 * 3600).unwrap();
        assert_eq!(mins(&c), 50);
        // Sayaçtan az: sayaç düzeltilir, toplam yine istenen
        set_task_total(&c, "a", "A", 10, T, T + 3 * 3600).unwrap();
        assert_eq!(mins(&c), 10);
        set_task_total(&c, "a", "A", 0, T, T + 4 * 3600).unwrap();
        assert_eq!(mins(&c), 0);
        // Başka işe dokunulmaz
        log_manual(&c, "b", "B", 15, T).unwrap();
        set_task_total(&c, "a", "A", 25, T, T + 5 * 3600).unwrap();
        let m = minutes_by_task(&c, T + 9 * 3600).unwrap();
        assert_eq!((m.get("a"), m.get("b")), (Some(&25), Some(&15)));
    }
}
