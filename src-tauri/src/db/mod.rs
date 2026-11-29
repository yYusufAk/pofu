pub mod backup;
pub mod cards;
pub mod decks;
pub mod focus;
pub mod learn;
pub mod profile;
pub mod progress;
pub mod reminders;
pub mod rituals;
pub mod tasks;

use std::path::Path;

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::error::{AppError, AppResult};

const MIGRATION_1: &str = "
CREATE TABLE tasks (id TEXT PRIMARY KEY, title TEXT NOT NULL, difficulty INTEGER NOT NULL DEFAULT 2 CHECK (difficulty BETWEEN 1 AND 3),
  due_at INTEGER, first_step TEXT, why TEXT, when_where TEXT, status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','done')),
  snooze_count INTEGER NOT NULL DEFAULT 0, snoozed_until INTEGER, started_at INTEGER, parent_id TEXT REFERENCES tasks(id), list_id TEXT,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, completed_at INTEGER, deleted_at INTEGER);
CREATE INDEX idx_tasks_open ON tasks(status, deleted_at);
CREATE TABLE nudges (id TEXT PRIMARY KEY, kind TEXT NOT NULL, ref_id TEXT NOT NULL, shown_at INTEGER NOT NULL, action TEXT, action_at INTEGER,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE INDEX idx_nudges_ref ON nudges(ref_id, shown_at);
CREATE TABLE day_profile (id INTEGER PRIMARY KEY CHECK (id = 1), wake_min INTEGER NOT NULL, sleep_min INTEGER NOT NULL, rmeq_score INTEGER NOT NULL,
  learned_json TEXT, updated_at INTEGER NOT NULL);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

const MIGRATION_2: &str = "
CREATE TABLE reminders (id TEXT PRIMARY KEY, title TEXT NOT NULL, rule_json TEXT NOT NULL, flex_min INTEGER, paused INTEGER NOT NULL DEFAULT 0,
  next_fire_at INTEGER, snoozed_until INTEGER, skipped_day TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE INDEX idx_reminders_due ON reminders(paused, deleted_at, next_fire_at);
";

const MIGRATION_3: &str = "
CREATE TABLE cards (id TEXT PRIMARY KEY, kind TEXT NOT NULL CHECK (kind IN ('qa','exposure')), front TEXT NOT NULL, back TEXT,
  pair_id TEXT, deck TEXT NOT NULL DEFAULT 'Genel', state TEXT NOT NULL DEFAULT 'new', stability REAL, difficulty REAL,
  due_at INTEGER, last_review_at INTEGER, reps INTEGER NOT NULL DEFAULT 0, lapses INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE INDEX idx_cards_due ON cards(deleted_at, state, due_at);
CREATE TABLE review_logs (id TEXT PRIMARY KEY, card_id TEXT NOT NULL, rating INTEGER NOT NULL, state_before TEXT NOT NULL,
  elapsed_days REAL NOT NULL, reviewed_at INTEGER NOT NULL);
CREATE INDEX idx_review_logs_card ON review_logs(card_id, reviewed_at);
";

const MIGRATION_4: &str = "
CREATE TABLE decks (name TEXT PRIMARY KEY, created_at INTEGER NOT NULL);
INSERT INTO decks (name, created_at) VALUES ('Genel', 0), ('İngilizce', 1), ('Ders', 2);
INSERT OR IGNORE INTO decks (name, created_at) SELECT DISTINCT deck, 3 FROM cards;
CREATE INDEX idx_cards_deck ON cards(deck);
";

const MIGRATION_5: &str = "
ALTER TABLE tasks ADD COLUMN picked_day TEXT;
ALTER TABLE tasks ADD COLUMN picked_rank INTEGER;
ALTER TABLE decks ADD COLUMN exam_day TEXT;
CREATE TABLE focus_sessions (id TEXT PRIMARY KEY, task_id TEXT, title TEXT NOT NULL,
  phase TEXT NOT NULL CHECK (phase IN ('work','break')), started_at INTEGER NOT NULL, planned_secs INTEGER NOT NULL,
  paused_at INTEGER, paused_secs INTEGER NOT NULL DEFAULT 0, ended_at INTEGER, outcome TEXT,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER);
CREATE INDEX idx_focus_active ON focus_sessions(ended_at);
";

/// Uygulamanın bildiği en son şema sürümü (migration sayısı).
pub const SCHEMA_VERSION: i32 = 5;

pub(crate) fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(MIGRATION_1),
        M::up(MIGRATION_2),
        M::up(MIGRATION_3),
        M::up(MIGRATION_4),
        M::up(MIGRATION_5),
    ])
}

pub(crate) fn migrate(conn: &mut Connection) -> AppResult<()> {
    migrations()
        .to_latest(conn)
        .map_err(|e| AppError::Other(format!("migration: {e}")))
}

pub fn open(path: &Path) -> AppResult<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AppError::Other(e.to_string()))?;
    }
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // Şema yükselecekse önce güvenlik yedeği (alınamazsa yükseltme yine de işlem içinde, güvenle yapılır).
    let version: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > 0
        && version < SCHEMA_VERSION
        && let Some(dir) = path.parent()
    {
        let _ = backup::create(
            &conn,
            &dir.join(backup::DIR),
            backup::BackupKind::Before,
            chrono::Local::now().naive_local(),
        );
    }
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> AppResult<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    Ok(conn)
}
