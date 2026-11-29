//! Test ortamı: `HADI_DATA_DIR` verilirse uygulama o klasörü kullanır ve sisteme dokunmaz
//! (tek örnek, global kısayol ve otomatik başlatma devre dışı). Gerçek veriye karışmadan denemek içindir.

use std::path::PathBuf;

pub fn data_dir_override() -> Option<PathBuf> {
    std::env::var_os("HADI_DATA_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn active() -> bool {
    data_dir_override().is_some()
}

/// Sadece debug sürümde: `<veri klasörü>/signals.json` varsa sistem sinyalleri oradan okunur
/// (uzakta olma, kilit, tam ekran gibi durumlar denenebilsin).
#[cfg(debug_assertions)]
pub fn signals() -> Option<crate::engine::delivery::Signals> {
    use crate::engine::delivery::{Signals, SystemMode};
    let raw = std::fs::read_to_string(data_dir_override()?.join("signals.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    Some(Signals {
        idle_secs: v["idle"].as_u64().unwrap_or(0),
        fg_changed_secs_ago: v["fgChanged"].as_u64(),
        mode: match v["mode"].as_str() {
            Some("fullscreen") => SystemMode::Fullscreen,
            Some("presentation") => SystemMode::Presentation,
            Some("locked") => SystemMode::Locked,
            _ => SystemMode::Normal,
        },
        own_app_focused: v["own"].as_bool().unwrap_or(false),
    })
}
