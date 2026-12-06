//! Yedekler: her gün otomatik, istenince elle. Geri yükleme tek işlemde yapılır; öncesinde şimdiki hâlin yedeği alınır.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use rusqlite::types::Value as Sql;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};

use super::SCHEMA_VERSION;
use crate::clock::LocalClock;
use crate::domain::{Card, DayProfile, Reminder, Settings, Task};
use crate::error::{AppError, AppResult};

pub const DIR: &str = "backups";
const KEEP_AUTO: usize = 7;
const KEEP_AUTO_WEEKS: usize = 4;
const KEEP_MANUAL: usize = 10;
const KEEP_BEFORE: usize = 5;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BackupKind {
    Auto,
    Manual,
    /// Geri yükleme ya da sürüm yükseltme öncesi alınan güvenlik yedeği.
    Before,
}

impl BackupKind {
    fn tag(self) -> &'static str {
        match self {
            Self::Auto => "oto",
            Self::Manual => "elle",
            Self::Before => "once",
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub kind: BackupKind,
    /// Alındığı an (unix).
    pub created_at: i64,
    pub size: u64,
}

fn io(e: std::io::Error) -> AppError {
    AppError::Other(format!("dosya: {e}"))
}

// Dosya adları eski adla ("hadi-") kalır: mevcut yedekler listede görünmeye devam etsin.
fn file_name(kind: BackupKind, at: NaiveDateTime) -> String {
    format!("hadi-{}-{}.db", kind.tag(), at.format("%Y-%m-%d_%H%M%S"))
}

/// Dosya adından tür ve yerel zaman; bizim adlandırmamız değilse None (klasördeki başka dosyalara dokunulmaz).
fn parse_name(name: &str) -> Option<(BackupKind, NaiveDateTime)> {
    let rest = name.strip_prefix("hadi-")?.strip_suffix(".db")?;
    let (tag, at) = rest.split_once('-')?;
    let kind = [BackupKind::Auto, BackupKind::Manual, BackupKind::Before]
        .into_iter()
        .find(|k| k.tag() == tag)?;
    let at = NaiveDateTime::parse_from_str(at, "%Y-%m-%d_%H%M%S").ok()?;
    Some((kind, at))
}

/// Bugün için otomatik yedek alınmış mı?
pub fn needs_auto(names: &[String], today: NaiveDate) -> bool {
    !names
        .iter()
        .filter_map(|n| parse_name(n))
        .any(|(k, at)| k == BackupKind::Auto && at.date() == today)
}

/// Silinecek yedekler. Otomatik: en yeni 7 + daha eskilerden hafta başına en yeni 1 (en fazla 4 hafta).
/// Elle: en yeni 10. Öncesi: en yeni 5. Adı bize ait olmayan dosyalar hiç listelenmez.
pub fn to_prune(names: &[String]) -> Vec<String> {
    let mut by_kind: BTreeMap<&str, Vec<(NaiveDateTime, &String)>> = BTreeMap::new();
    for n in names {
        if let Some((k, at)) = parse_name(n) {
            by_kind.entry(k.tag()).or_default().push((at, n));
        }
    }
    let mut out = Vec::new();
    for (tag, mut v) in by_kind {
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        match tag {
            "oto" => {
                let mut weeks = Vec::new();
                for (at, n) in v.into_iter().skip(KEEP_AUTO) {
                    let w = at.date().iso_week();
                    let key = (w.year(), w.week());
                    if !weeks.contains(&key) && weeks.len() < KEEP_AUTO_WEEKS {
                        weeks.push(key);
                    } else {
                        out.push(n.clone());
                    }
                }
            }
            _ => {
                let keep = if tag == "elle" {
                    KEEP_MANUAL
                } else {
                    KEEP_BEFORE
                };
                out.extend(v.into_iter().skip(keep).map(|(_, n)| n.clone()));
            }
        }
    }
    out
}

fn names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| parse_name(n).is_some())
                .collect()
        })
        .unwrap_or_default()
}

pub fn list(dir: &Path, clk: &dyn LocalClock) -> Vec<BackupInfo> {
    let mut v: Vec<BackupInfo> = names(dir)
        .into_iter()
        .filter_map(|name| {
            let (kind, at) = parse_name(&name)?;
            let size = fs::metadata(dir.join(&name)).ok()?.len();
            Some(BackupInfo {
                name,
                kind,
                created_at: clk.to_unix(at),
                size,
            })
        })
        .collect();
    v.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| b.name.cmp(&a.name))
    });
    v
}

/// Canlı veritabanının tutarlı bir kopyasını alır (WAL dahil) ve eskileri ayıklar. Dosya adını döndürür.
pub fn create(
    conn: &Connection,
    dir: &Path,
    kind: BackupKind,
    now: NaiveDateTime,
) -> AppResult<String> {
    fs::create_dir_all(dir).map_err(io)?;
    let name = file_name(kind, now);
    let tmp = dir.join(format!("{name}.tmp"));
    let _ = fs::remove_file(&tmp);
    conn.execute("VACUUM INTO ?1", [tmp.to_string_lossy().as_ref()])?;
    let dest = dir.join(&name);
    let _ = fs::remove_file(&dest);
    fs::rename(&tmp, &dest).map_err(io)?;
    for old in to_prune(&names(dir)) {
        let _ = fs::remove_file(dir.join(old));
    }
    Ok(name)
}

/// Bugünün otomatik yedeği yoksa alır. `Some(ad)` → yeni yedek alındı.
pub fn create_auto_if_needed(
    conn: &Connection,
    dir: &Path,
    now: NaiveDateTime,
) -> AppResult<Option<String>> {
    if !needs_auto(&names(dir), now.date()) {
        return Ok(None);
    }
    create(conn, dir, BackupKind::Auto, now).map(Some)
}

fn tables(conn: &Connection) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT name FROM main.sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn columns(conn: &Connection, table: &str) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM pragma_table_info(?1)")?;
    let rows = stmt.query_map([table], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Geçici dosya: işi bitince (hata olsa da) yan dosyalarıyla birlikte silinir.
struct TempDb(PathBuf);

impl TempDb {
    fn new(work_dir: &Path) -> AppResult<Self> {
        fs::create_dir_all(work_dir).map_err(io)?;
        let t = Self(work_dir.join(format!("geri-yukleme-{}.tmp", uuid::Uuid::now_v7())));
        Ok(t)
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut p = self.0.clone().into_os_string();
            p.push(suffix);
            let _ = fs::remove_file(PathBuf::from(p));
        }
    }
}

/// `src` dosyasındaki (en son şemaya yükseltilmiş) veriyi canlı veritabanının yerine koyar: hepsi ya da hiçbiri.
fn replace_all_from(conn: &Connection, src: &Path) -> AppResult<()> {
    conn.execute(
        "ATTACH DATABASE ?1 AS src",
        [src.to_string_lossy().as_ref()],
    )?;
    let copy = || -> AppResult<()> {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
        for t in tables(&tx)? {
            let cols = columns(&tx, &t)?
                .iter()
                .map(|c| format!("\"{c}\""))
                .collect::<Vec<_>>()
                .join(", ");
            tx.execute_batch(&format!(
                "DELETE FROM main.\"{t}\"; INSERT INTO main.\"{t}\" ({cols}) SELECT {cols} FROM src.\"{t}\";"
            ))?;
        }
        tx.commit()?;
        Ok(())
    };
    let res = copy();
    let _ = conn.execute_batch("DETACH DATABASE src");
    res
}

fn newer() -> AppError {
    AppError::Validation("backup: newer version".into())
}

fn not_ours() -> AppError {
    AppError::Validation("backup: not a Hadi backup".into())
}

/// Geri yüklemeden sonra: kategoriler eksiksiz olsun, yarım kalmış odak oturumu kapansın,
/// kaçmış hatırlatıcılar üst üste gelmesin (sonraki zamanlarına ilerler).
fn tidy_after_restore(conn: &Connection, clk: &dyn LocalClock, now: i64) -> AppResult<()> {
    conn.execute(
        "INSERT OR IGNORE INTO decks (name, created_at) VALUES ('Genel', 0)",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO decks (name, created_at) SELECT DISTINCT deck, ?1 FROM cards",
        [now],
    )?;
    conn.execute(
        "UPDATE focus_sessions SET ended_at=?1, outcome='abandoned', updated_at=?1 WHERE ended_at IS NULL",
        [now],
    )?;
    super::reminders::skip_missed(conn, clk, now)
}

/// Klasördeki bir .db yedeğinden geri yükler.
pub fn restore_file(
    conn: &Connection,
    dir: &Path,
    name: &str,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<()> {
    // Sadece kendi adlandırdığımız dosyalar (yol karakteri içeremez).
    if parse_name(name).is_none() {
        return Err(not_ours());
    }
    let src = dir.join(name);
    if !src.is_file() {
        return Err(AppError::NotFound(name.to_owned()));
    }
    let tmp = TempDb::new(dir)?;
    fs::copy(&src, &tmp.0).map_err(io)?;
    {
        let c = Connection::open(&tmp.0)?;
        let version: i32 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(newer());
        }
        let has_tasks: bool = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='tasks')",
            [],
            |r| r.get(0),
        )?;
        if version < 1 || !has_tasks {
            return Err(not_ours());
        }
        let ok: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if ok != "ok" {
            return Err(AppError::Validation("backup: damaged".into()));
        }
    }
    {
        // En son şemaya yükselt (eski sürüm yedekleri için).
        let mut c = Connection::open(&tmp.0)?;
        super::migrate(&mut c)?;
        let _ = c.pragma_update(None, "journal_mode", "DELETE");
    }
    create(conn, dir, BackupKind::Before, clk.to_local(now))?;
    replace_all_from(conn, &tmp.0)?;
    tidy_after_restore(conn, clk, now)
}

// --- JSON ---

fn to_json(v: Sql) -> Json {
    match v {
        Sql::Null => Json::Null,
        Sql::Integer(i) => json!(i),
        Sql::Real(f) => json!(f),
        Sql::Text(s) => Json::String(s),
        Sql::Blob(_) => Json::Null,
    }
}

fn to_sql(v: &Json) -> Sql {
    match v {
        Json::Null | Json::Array(_) | Json::Object(_) => Sql::Null,
        Json::Bool(b) => Sql::Integer(i64::from(*b)),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Sql::Real(n.as_f64().unwrap_or(0.0)), Sql::Integer),
        Json::String(s) => Sql::Text(s.clone()),
    }
}

/// Bütün tabloların okunabilir tam dökümü.
pub fn export_json(conn: &Connection, now: i64) -> AppResult<String> {
    let mut out = Map::new();
    for t in tables(conn)? {
        let cols = columns(conn, &t)?;
        let mut stmt = conn.prepare(&format!("SELECT * FROM main.\"{t}\""))?;
        let mut rows = stmt.query([])?;
        let mut list = Vec::new();
        while let Some(r) = rows.next()? {
            let mut o = Map::new();
            for (i, c) in cols.iter().enumerate() {
                o.insert(c.clone(), to_json(r.get::<_, Sql>(i)?));
            }
            list.push(Json::Object(o));
        }
        out.insert(t, Json::Array(list));
    }
    let doc = json!({
        "app": "Hadi", // eski ad; eski yedekler okunabilsin diye değişmez (runtime::legacy)
        "version": 2,
        "schema": SCHEMA_VERSION,
        "exportedAt": now,
        "tables": out,
    });
    serde_json::to_string_pretty(&doc).map_err(|e| AppError::Other(e.to_string()))
}

fn clear_all(conn: &Connection) -> AppResult<()> {
    conn.execute_batch("PRAGMA foreign_keys = OFF")?;
    for t in tables(conn)? {
        conn.execute_batch(&format!("DELETE FROM \"{t}\""))?;
    }
    Ok(())
}

fn insert_row(
    conn: &Connection,
    table: &str,
    cols: &[String],
    row: &Map<String, Json>,
) -> AppResult<()> {
    let present: Vec<&String> = cols.iter().filter(|c| row.contains_key(*c)).collect();
    if present.is_empty() {
        return Ok(());
    }
    let names = present
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let marks = vec!["?"; present.len()].join(", ");
    let values: Vec<Sql> = present.iter().map(|c| to_sql(&row[*c])).collect();
    conn.execute(
        &format!("INSERT INTO \"{table}\" ({names}) VALUES ({marks})"),
        rusqlite::params_from_iter(values),
    )?;
    Ok(())
}

fn fill_v2(conn: &Connection, doc: &Json) -> AppResult<()> {
    let schema = doc["schema"].as_i64().unwrap_or(0);
    if schema > i64::from(SCHEMA_VERSION) {
        return Err(newer());
    }
    let Some(dump) = doc["tables"].as_object() else {
        return Err(not_ours());
    };
    if !dump.contains_key("tasks") {
        return Err(not_ours());
    }
    for t in tables(conn)? {
        let cols = columns(conn, &t)?;
        for row in dump.get(&t).and_then(Json::as_array).into_iter().flatten() {
            if let Some(o) = row.as_object() {
                insert_row(conn, &t, &cols, o)?;
            }
        }
    }
    Ok(())
}

/// İlk sürümün JSON yedeği: görünür görevler, hatırlatıcılar, kartlar, profil ve ayarlar.
fn fill_v1(conn: &Connection, doc: &Json) -> AppResult<()> {
    let bad = |e: serde_json::Error| AppError::Validation(format!("backup: {e}"));
    let list = |key: &str| doc.get(key).cloned().unwrap_or_else(|| json!([]));
    let tasks: Vec<Task> = serde_json::from_value(list("tasks")).map_err(bad)?;
    let reminders: Vec<Reminder> = serde_json::from_value(list("reminders")).map_err(bad)?;
    let cards: Vec<Card> = serde_json::from_value(list("cards")).map_err(bad)?;
    for t in tasks {
        conn.execute(
            "INSERT INTO tasks (id, title, difficulty, due_at, first_step, why, when_where, status, snooze_count, snoozed_until, started_at, parent_id, created_at, updated_at, completed_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                t.id, t.title, t.difficulty as i64, t.due_at, t.first_step, t.why, t.when_where,
                if t.status == crate::domain::TaskStatus::Done { "done" } else { "open" },
                t.snooze_count, t.snoozed_until, t.started_at, t.parent_id, t.created_at, t.updated_at, t.completed_at
            ],
        )?;
    }
    for r in reminders {
        let rule = serde_json::to_string(&r.rule).map_err(bad)?;
        conn.execute(
            "INSERT INTO reminders (id, title, rule_json, flex_min, paused, next_fire_at, snoozed_until, skipped_day, created_at, updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![r.id, r.title, rule, r.flex_min, r.paused, r.next_fire_at, r.snoozed_until, r.skipped_day, r.created_at, r.updated_at],
        )?;
    }
    for c in cards {
        super::cards::insert_full(conn, &c)?;
    }
    if let Ok(Some(p)) = serde_json::from_value::<Option<DayProfile>>(doc["profile"].clone()) {
        super::profile::save_profile(conn, &p, 0)?;
    }
    if let Ok(s) = serde_json::from_value::<Settings>(doc["settings"].clone()) {
        super::profile::save_settings(conn, &s)?;
    }
    Ok(())
}

/// JSON yedeğinden (eski ya da yeni biçim) geri yükler.
pub fn restore_json(
    conn: &Connection,
    dir: &Path,
    text: &str,
    clk: &dyn LocalClock,
    now: i64,
) -> AppResult<()> {
    let doc: Json = serde_json::from_str(text).map_err(|_| not_ours())?;
    if doc["app"] != "Hadi" {
        return Err(not_ours());
    }
    let tmp = TempDb::new(dir)?;
    {
        let mut c = Connection::open(&tmp.0)?;
        super::migrate(&mut c)?;
        clear_all(&c)?;
        let tx = c.unchecked_transaction()?;
        match doc["version"].as_i64() {
            Some(1) => fill_v1(&tx, &doc)?,
            Some(2) => fill_v2(&tx, &doc)?,
            Some(_) => return Err(newer()),
            None => return Err(not_ours()),
        }
        tx.commit()?;
    }
    create(conn, dir, BackupKind::Before, clk.to_local(now))?;
    replace_all_from(conn, &tmp.0)?;
    tidy_after_restore(conn, clk, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::UtcClock;
    use crate::db::{self, cards, decks, profile, reminders, tasks};
    use crate::domain::{CardKind, Difficulty, NewCard, NewReminder, NewTask};
    use crate::engine::fsrs::Rating;
    use crate::engine::recurrence::Rule;

    const NOW: i64 = 1_795_950_000; // 2026-11-29

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    struct Dir(PathBuf);
    impl Dir {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("hadi-test-{}", uuid::Uuid::now_v7()));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn task(c: &Connection, title: &str) -> Task {
        tasks::create(
            c,
            NewTask {
                title: title.into(),
                difficulty: Difficulty::Hard,
                due_at: Some(NOW + 5),
            },
            NOW,
        )
        .unwrap()
    }

    fn card(c: &Connection, front: &str, deck: &str) -> Card {
        cards::create(
            c,
            NewCard {
                kind: CardKind::Qa,
                front: front.into(),
                back: Some("cevap".into()),
                reverse: false,
                deck: Some(deck.into()),
            },
            NOW,
        )
        .unwrap()
        .remove(0)
    }

    fn daily(c: &Connection, title: &str, now: i64) -> Reminder {
        reminders::create(
            c,
            NewReminder {
                title: title.into(),
                rule: Rule::Weekly {
                    days: 127,
                    times: vec![9 * 60],
                },
                flex_min: None,
            },
            &UtcClock,
            now,
        )
        .unwrap()
    }

    #[test]
    fn names_roundtrip_and_foreign_files_are_ignored() {
        let n = file_name(BackupKind::Auto, at("2026-11-29 09:05:07"));
        assert_eq!(n, "hadi-oto-2026-11-29_090507.db");
        assert_eq!(
            parse_name(&n),
            Some((BackupKind::Auto, at("2026-11-29 09:05:07")))
        );
        for bad in [
            "hadi.db",
            "../hadi-oto-2026-11-29_090507.db",
            "hadi-oto-2026-11-29.db",
            "hadi-x-2026-11-29_090507.db",
        ] {
            assert_eq!(parse_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn one_automatic_backup_per_day() {
        let n = vec![
            file_name(BackupKind::Auto, at("2026-11-28 09:00:00")),
            file_name(BackupKind::Manual, at("2026-11-29 08:00:00")),
        ];
        assert!(needs_auto(&n, at("2026-11-29 10:00:00").date()));
        assert!(!needs_auto(&n, at("2026-11-28 23:00:00").date()));
    }

    #[test]
    fn prune_keeps_a_week_of_days_and_a_month_of_weeks() {
        let day = |i: i64| at("2026-11-29 09:00:00") - chrono::Duration::days(i);
        let mut n: Vec<String> = (0..60)
            .map(|i| file_name(BackupKind::Auto, day(i)))
            .collect();
        n.extend((0..12).map(|i| file_name(BackupKind::Manual, day(i))));
        n.extend((0..7).map(|i| file_name(BackupKind::Before, day(i))));
        n.push("notlarim.db".into());
        let gone = to_prune(&n);
        let kept: Vec<&String> = n.iter().filter(|x| !gone.contains(x)).collect();
        let count = |tag: &str| kept.iter().filter(|x| x.contains(tag)).count();
        assert_eq!(count("-oto-"), 11);
        assert_eq!(count("-elle-"), 10);
        assert_eq!(count("-once-"), 5);
        assert!(kept.contains(&&"notlarim.db".to_string()));
        // En yeni 7 gün duruyor
        for i in 0..7 {
            assert!(kept.contains(&&file_name(BackupKind::Auto, day(i))));
        }
    }

    #[test]
    fn backup_and_restore_roundtrip() {
        let d = Dir::new();
        let c = db::open(&d.0.join("hadi.db")).unwrap();
        let t = task(&c, "eski görev");
        let k = card(&c, "apple", "Biyoloji");
        cards::apply_review(&c, &k.id, Rating::Good, NOW).unwrap();
        let name = create(
            &c,
            &d.0.join(DIR),
            BackupKind::Manual,
            at("2026-11-29 10:00:00"),
        )
        .unwrap();

        tasks::soft_delete(&c, &t.id, NOW).unwrap();
        task(&c, "yeni görev");
        card(&c, "pear", "Tarih");
        restore_file(&c, &d.0.join(DIR), &name, &UtcClock, NOW + 60).unwrap();

        let titles: Vec<String> = tasks::list_open(&c)
            .unwrap()
            .into_iter()
            .map(|t| t.title)
            .collect();
        assert_eq!(titles, ["eski görev"]);
        let cards_now = cards::list(&c, None).unwrap();
        assert_eq!(cards_now.len(), 1);
        assert_eq!(cards_now[0].reps, 1);
        let names: Vec<String> = decks::list(&c, NOW)
            .unwrap()
            .into_iter()
            .map(|x| x.name)
            .collect();
        assert!(names.contains(&"Biyoloji".into()) && !names.contains(&"Tarih".into()));
        // Öncesi yedeği alındı: geri yüklenen hâlden de dönülebilir
        let before = list(&d.0.join(DIR), &UtcClock)
            .into_iter()
            .find(|b| b.kind == BackupKind::Before)
            .unwrap();
        restore_file(&c, &d.0.join(DIR), &before.name, &UtcClock, NOW + 120).unwrap();
        assert_eq!(cards::list(&c, None).unwrap().len(), 2);
        // Geçici dosya kalmadı
        assert!(fs::read_dir(d.0.join(DIR)).unwrap().all(|e| {
            let n = e.unwrap().file_name().into_string().unwrap();
            parse_name(&n).is_some()
        }));
    }

    #[test]
    fn restore_upgrades_old_backups() {
        let d = Dir::new();
        let dir = d.0.join(DIR);
        fs::create_dir_all(&dir).unwrap();
        let name = file_name(BackupKind::Auto, at("2026-11-01 09:00:00"));
        {
            let mut old = Connection::open(dir.join(&name)).unwrap();
            db::migrations().to_version(&mut old, 3).unwrap();
            old.execute("INSERT INTO cards (id, kind, front, created_at, updated_at, deck) VALUES ('k1','exposure','not',1,1,'Kimya')", []).unwrap();
        }
        let c = db::open(&d.0.join("hadi.db")).unwrap();
        restore_file(&c, &dir, &name, &UtcClock, NOW).unwrap();
        assert_eq!(cards::list(&c, None).unwrap()[0].front, "not");
        let names: Vec<String> = decks::list(&c, NOW)
            .unwrap()
            .into_iter()
            .map(|x| x.name)
            .collect();
        assert!(names.contains(&"Kimya".into()) && names.contains(&"Genel".into()));
    }

    #[test]
    fn foreign_damaged_and_newer_files_are_refused_and_nothing_changes() {
        let d = Dir::new();
        let dir = d.0.join(DIR);
        fs::create_dir_all(&dir).unwrap();
        let c = db::open(&d.0.join("hadi.db")).unwrap();
        task(&c, "duruyor");
        let n1 = file_name(BackupKind::Manual, at("2026-11-01 09:00:00"));
        fs::write(dir.join(&n1), b"bu bir veritabani degil, duz metin dosyasi").unwrap();
        assert!(restore_file(&c, &dir, &n1, &UtcClock, NOW).is_err());
        let n2 = file_name(BackupKind::Manual, at("2026-11-02 09:00:00"));
        Connection::open(dir.join(&n2))
            .unwrap()
            .execute_batch("CREATE TABLE baska (x)")
            .unwrap();
        assert!(restore_file(&c, &dir, &n2, &UtcClock, NOW).is_err());
        let n3 = file_name(BackupKind::Manual, at("2026-11-03 09:00:00"));
        {
            let f = Connection::open(dir.join(&n3)).unwrap();
            f.execute_batch("CREATE TABLE tasks (x)").unwrap();
            f.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
                .unwrap();
        }
        assert!(restore_file(&c, &dir, &n3, &UtcClock, NOW).is_err());
        assert!(restore_file(&c, &dir, "../hadi.db", &UtcClock, NOW).is_err());
        assert_eq!(tasks::list_open(&c).unwrap().len(), 1);
    }

    #[test]
    fn json_roundtrip_is_complete() {
        let d = Dir::new();
        let c = db::open(&d.0.join("hadi.db")).unwrap();
        let t = task(&c, "görev");
        tasks::complete(&c, &t.id, NOW).unwrap();
        let k = card(&c, "apple", "Biyoloji");
        cards::apply_review(&c, &k.id, Rating::Again, NOW).unwrap();
        profile::log_nudge_shown(&c, "task", &t.id, NOW).unwrap();
        let text = export_json(&c, NOW).unwrap();

        let d2 = Dir::new();
        let c2 = db::open(&d2.0.join("hadi.db")).unwrap();
        task(&c2, "bu gidecek");
        restore_json(&c2, &d2.0.join(DIR), &text, &UtcClock, NOW).unwrap();
        assert_eq!(tasks::get(&c2, &t.id).unwrap().completed_at, Some(NOW));
        assert!(tasks::list_open(&c2).unwrap().is_empty());
        assert_eq!(
            cards::get(&c2, &k.id).unwrap(),
            cards::get(&c, &k.id).unwrap()
        );
        let count = |sql: &str| c2.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!(count("SELECT COUNT(*) FROM review_logs"), 1);
        assert_eq!(count("SELECT COUNT(*) FROM nudges"), 1);
        assert_eq!(export_json(&c2, NOW).unwrap(), text);
    }

    #[test]
    fn first_version_json_still_restores() {
        let d = Dir::new();
        let c = db::open(&d.0.join("hadi.db")).unwrap();
        let t = task(&c, "görev");
        let k = card(&c, "apple", "Biyoloji");
        let r = daily(&c, "ilaç", NOW);
        // İlk sürümün ürettiği biçim
        let text = json!({
            "app": "Hadi", "version": 1, "exportedAt": NOW,
            "profile": profile::get_profile(&c).unwrap(),
            "settings": profile::get_settings(&c).unwrap(),
            "tasks": [t], "reminders": [r], "cards": [k],
        })
        .to_string();
        let d2 = Dir::new();
        let c2 = db::open(&d2.0.join("hadi.db")).unwrap();
        restore_json(&c2, &d2.0.join(DIR), &text, &UtcClock, NOW).unwrap();
        assert_eq!(tasks::list_open(&c2).unwrap()[0].title, "görev");
        assert_eq!(reminders::list(&c2).unwrap()[0].title, "ilaç");
        assert_eq!(cards::list(&c2, None).unwrap()[0].deck, "Biyoloji");
        let names: Vec<String> = decks::list(&c2, NOW)
            .unwrap()
            .into_iter()
            .map(|x| x.name)
            .collect();
        assert!(names.contains(&"Biyoloji".into()));
        // Yabancı ya da bozuk JSON reddedilir
        for bad in [
            "{}",
            "düz metin",
            r#"{"app":"Baska","version":1}"#,
            r#"{"app":"Hadi","version":99}"#,
        ] {
            assert!(
                restore_json(&c2, &d2.0.join(DIR), bad, &UtcClock, NOW).is_err(),
                "{bad}"
            );
        }
        assert_eq!(tasks::list_open(&c2).unwrap().len(), 1);
    }

    #[test]
    fn missed_reminders_do_not_pile_up_after_restore() {
        let d = Dir::new();
        let c = db::open(&d.0.join("hadi.db")).unwrap();
        daily(&c, "ilaç", NOW - 10 * 86_400);
        let name = create(
            &c,
            &d.0.join(DIR),
            BackupKind::Manual,
            at("2026-11-19 10:00:00"),
        )
        .unwrap();
        restore_file(&c, &d.0.join(DIR), &name, &UtcClock, NOW).unwrap();
        assert!(reminders::due(&c, NOW).unwrap().is_empty());
        assert!(reminders::list(&c).unwrap()[0].next_fire_at.unwrap() > NOW);
    }

    #[test]
    fn upgrading_the_schema_takes_a_safety_backup_first() {
        let d = Dir::new();
        let path = d.0.join("hadi.db");
        {
            let mut old = Connection::open(&path).unwrap();
            db::migrations().to_version(&mut old, 4).unwrap();
        }
        db::open(&path).unwrap();
        let v = list(&d.0.join(DIR), &UtcClock);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].kind, BackupKind::Before);
        // Zaten güncelse yedek alınmaz
        db::open(&path).unwrap();
        assert_eq!(list(&d.0.join(DIR), &UtcClock).len(), 1);
    }
}
