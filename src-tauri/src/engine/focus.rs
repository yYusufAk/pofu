//! Odak oturumu hesabı: geçen süre, duraklatma ve sürenin dolması.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Work,
    Break,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FocusSession {
    pub id: String,
    pub task_id: Option<String>,
    pub title: String,
    pub phase: Phase,
    pub started_at: i64,
    /// 0 = serbest (süresiz); `FLOW_CHECK_SECS`'te bir sorulur.
    pub planned_secs: i64,
    pub paused_at: Option<i64>,
    pub paused_secs: i64,
}

/// Serbest odakta bu kadar sonra "mola ister misin?" diye sorulur.
pub const FLOW_CHECK_SECS: i64 = 90 * 60;

/// Bu kadar süre duraklatılmış kalan odak kendiliğinden biter (unutulmuş duraklama hatırlatmaları susturmasın).
pub const PAUSE_LIMIT_SECS: i64 = 30 * 60;

impl FocusSession {
    /// Duraklamalar hariç geçen süre.
    pub fn elapsed(&self, now: i64) -> i64 {
        (self.paused_at.unwrap_or(now) - self.started_at - self.paused_secs).max(0)
    }

    pub fn target_secs(&self) -> i64 {
        if self.planned_secs > 0 {
            self.planned_secs
        } else {
            FLOW_CHECK_SECS
        }
    }

    /// Duraklatılıp unutulmuş mu?
    pub fn pause_expired(&self, now: i64) -> bool {
        self.paused_at.is_some_and(|p| now - p >= PAUSE_LIMIT_SECS)
    }

    /// Süre doldu mu? Duraklatılmışken dolmaz.
    pub fn is_over(&self, now: i64) -> bool {
        self.paused_at.is_none() && self.elapsed(now) >= self.target_secs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(planned: i64) -> FocusSession {
        FocusSession {
            id: "f".into(),
            task_id: None,
            title: "Rapor".into(),
            phase: Phase::Work,
            started_at: 1000,
            planned_secs: planned,
            paused_at: None,
            paused_secs: 0,
        }
    }

    #[test]
    fn counts_and_finishes() {
        let f = s(1500);
        assert_eq!(f.elapsed(1600), 600);
        assert!(!f.is_over(2499));
        assert!(f.is_over(2500));
        // Saat geri alınırsa eksiye düşmez
        assert_eq!(f.elapsed(500), 0);
    }

    #[test]
    fn pauses_do_not_count() {
        let mut f = s(1500);
        f.paused_at = Some(1600);
        assert_eq!(f.elapsed(9000), 600);
        assert!(!f.is_over(90_000));
        f.paused_at = None;
        f.paused_secs = 400;
        assert_eq!(f.elapsed(2000), 600);
        assert!(f.is_over(2900));
    }

    #[test]
    fn forgotten_pause_expires() {
        let mut f = s(1500);
        assert!(!f.pause_expired(1_000_000));
        f.paused_at = Some(2000);
        assert!(!f.pause_expired(2000 + 29 * 60));
        assert!(f.pause_expired(2000 + 30 * 60));
    }

    #[test]
    fn free_mode_checks_in_every_ninety_minutes() {
        let f = s(0);
        assert!(!f.is_over(1000 + 89 * 60));
        assert!(f.is_over(1000 + 90 * 60));
    }
}
