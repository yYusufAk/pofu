//! Arayüzün çağırdığı Tauri komutları, alana göre bölünmüş.

pub mod availability;
pub mod backup;
pub mod cards;
pub mod focus;
pub mod popup;
pub mod profile;
pub mod progress;
pub mod reminders;
pub mod ritual;
pub mod speech;
pub mod tasks;

use crate::db;
use crate::domain::DayProfile;
use crate::error::{AppError, AppResult};

pub(crate) fn require_profile(conn: &rusqlite::Connection) -> AppResult<DayProfile> {
    db::profile::get_profile(conn)?.ok_or_else(|| AppError::NotFound("profile".into()))
}
