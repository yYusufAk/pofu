//! FSRS-5 zamanlayıcısı (varsayılan ağırlıklar, hedef hatırlama 0,90).
//! Formüller: open-spaced-repetition / FSRS-5 algoritması. Parametre eğitimi yok; sadece zamanlama.

use chrono::Duration;
use serde::{Deserialize, Serialize};

const W: [f64; 19] = [
    0.40255, 1.18385, 3.173, 15.69105, 7.1949, 0.5345, 1.4604, 0.0046, 1.54575, 0.1192, 1.01925,
    1.9395, 0.11, 0.29605, 2.2698, 0.2315, 2.9898, 0.51655, 0.6621,
];
const DECAY: f64 = -0.5;
const FACTOR: f64 = 19.0 / 81.0;
const TARGET_RETENTION: f64 = 0.9;
const MAX_INTERVAL_DAYS: f64 = 36_500.0;
const MIN_STABILITY: f64 = 0.01;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Rating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

impl Rating {
    fn g(self) -> f64 {
        f64::from(self as u8)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CardState {
    New,
    Learning,
    Review,
    Relearning,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub stability: f64,
    pub difficulty: f64,
}

pub fn retrievability(elapsed_days: f64, stability: f64) -> f64 {
    (1.0 + FACTOR * elapsed_days.max(0.0) / stability.max(MIN_STABILITY)).powf(DECAY)
}

/// Hatırlama olasılığının hedefe (0,90) düşeceği gün sayısı; en az 1 gün.
pub fn next_interval_days(stability: f64) -> f64 {
    let raw = stability / FACTOR * (TARGET_RETENTION.powf(1.0 / DECAY) - 1.0);
    raw.round().clamp(1.0, MAX_INTERVAL_DAYS)
}

fn init_difficulty(r: Rating) -> f64 {
    (W[4] - (W[5] * (r.g() - 1.0)).exp() + 1.0).clamp(1.0, 10.0)
}

fn next_difficulty(d: f64, r: Rating) -> f64 {
    let delta = -W[6] * (r.g() - 3.0);
    let damped = d + delta * (10.0 - d) / 9.0;
    (W[7] * init_difficulty(Rating::Easy) + (1.0 - W[7]) * damped).clamp(1.0, 10.0)
}

fn recall_stability(m: Memory, ret: f64, r: Rating) -> f64 {
    let hard = if r == Rating::Hard { W[15] } else { 1.0 };
    let easy = if r == Rating::Easy { W[16] } else { 1.0 };
    m.stability
        * (W[8].exp()
            * (11.0 - m.difficulty)
            * m.stability.powf(-W[9])
            * ((W[10] * (1.0 - ret)).exp() - 1.0)
            * hard
            * easy
            + 1.0)
}

fn forget_stability(m: Memory, ret: f64) -> f64 {
    let s = W[11]
        * m.difficulty.powf(-W[12])
        * ((m.stability + 1.0).powf(W[13]) - 1.0)
        * (W[14] * (1.0 - ret)).exp();
    s.min(m.stability)
}

/// Bir puanlamadan sonraki bellek durumu. `mem` yoksa kart yenidir.
pub fn schedule(mem: Option<Memory>, elapsed_days: f64, r: Rating) -> Memory {
    let Some(m) = mem else {
        return Memory {
            stability: W[r as usize - 1],
            difficulty: init_difficulty(r),
        };
    };
    let stability = if elapsed_days < 1.0 {
        m.stability * (W[17] * (r.g() - 3.0 + W[18])).exp()
    } else {
        let ret = retrievability(elapsed_days, m.stability);
        if r == Rating::Again {
            forget_stability(m, ret)
        } else {
            recall_stability(m, ret, r)
        }
    };
    Memory {
        stability: stability.max(MIN_STABILITY),
        difficulty: next_difficulty(m.difficulty, r),
    }
}

/// "Unuttum" sonrası kısa ara: kart hemen değil, biraz sonra (sonraki tekrar oturumunda) yeniden sorulur.
/// Hemen tekrar yerine kısa bir boşluk bırakmak kalıcılığı artırır (aralıklı geri çağırma).
pub const AGAIN_DELAY_MINUTES: i64 = 10;

/// Bir sonraki tekrara kadar geçecek süre: Unuttum 10 dk; diğerleri FSRS kararlılığından gün aralığı
/// (hedef hatırlama %90). Yeni kartta Zor ≈1 gün, Orta ≈3 gün, Kolay ≈2 hafta.
pub fn due_after(mem: &Memory, r: Rating) -> Duration {
    match r {
        Rating::Again => Duration::minutes(AGAIN_DELAY_MINUTES),
        _ => Duration::days(next_interval_days(mem.stability) as i64),
    }
}

pub fn next_state(state: CardState, r: Rating) -> CardState {
    match (state, r) {
        (CardState::Review, Rating::Again) => CardState::Relearning,
        (CardState::Review, _) => CardState::Review,
        (CardState::Relearning, Rating::Again | Rating::Hard) => CardState::Relearning,
        (_, Rating::Again | Rating::Hard) => CardState::Learning,
        _ => CardState::Review,
    }
}

/// Düğme altı ipuçları: Again/Hard/Good/Easy için sonraki tekrar süreleri.
pub fn preview(mem: Option<Memory>, elapsed_days: f64) -> [Duration; 4] {
    [Rating::Again, Rating::Hard, Rating::Good, Rating::Easy]
        .map(|r| due_after(&schedule(mem, elapsed_days, r), r))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn new_card_initial_stability_by_rating() {
        assert!(close(schedule(None, 0.0, Rating::Good).stability, 3.173));
        assert!(close(schedule(None, 0.0, Rating::Easy).stability, 15.69105));
        assert!(close(schedule(None, 0.0, Rating::Again).stability, 0.40255));
        let d_good = schedule(None, 0.0, Rating::Good).difficulty;
        let d_again = schedule(None, 0.0, Rating::Again).difficulty;
        assert!(d_again > d_good);
        assert!((1.0..=10.0).contains(&d_good));
    }

    #[test]
    fn interval_equals_stability_at_90_percent() {
        assert!((next_interval_days(10.0) - 10.0).abs() < 0.5);
        assert_eq!(next_interval_days(0.2), 1.0);
        assert!((retrievability(10.0, 10.0) - 0.9).abs() < 1e-9);
    }

    #[test]
    fn retrievability_decays() {
        assert!(close(retrievability(0.0, 5.0), 1.0));
        let mut prev = 1.0;
        for t in 1..30 {
            let r = retrievability(f64::from(t), 5.0);
            assert!(r < prev);
            prev = r;
        }
    }

    #[test]
    fn success_grows_stability_and_easy_grows_more() {
        let m = Memory {
            stability: 10.0,
            difficulty: 5.0,
        };
        let hard = schedule(Some(m), 10.0, Rating::Hard).stability;
        let good = schedule(Some(m), 10.0, Rating::Good).stability;
        let easy = schedule(Some(m), 10.0, Rating::Easy).stability;
        assert!(hard > 10.0, "{hard}");
        assert!(good > hard && easy > good, "{hard} {good} {easy}");
    }

    #[test]
    fn lapse_shrinks_stability() {
        let m = Memory {
            stability: 30.0,
            difficulty: 5.0,
        };
        assert!(schedule(Some(m), 30.0, Rating::Again).stability < 30.0);
    }

    #[test]
    fn difficulty_stays_in_bounds() {
        let mut m = schedule(None, 0.0, Rating::Good);
        for _ in 0..50 {
            m = schedule(Some(m), 2.0, Rating::Again);
        }
        assert!(m.difficulty <= 10.0 && m.difficulty >= 1.0);
        for _ in 0..50 {
            m = schedule(Some(m), 2.0, Rating::Easy);
        }
        assert!(m.difficulty >= 1.0 && m.difficulty <= 10.0);
        assert!(m.stability.is_finite() && m.stability > 0.0);
    }

    #[test]
    fn same_day_review_changes_stability_gently() {
        let m = Memory {
            stability: 3.0,
            difficulty: 5.0,
        };
        let s = schedule(Some(m), 0.01, Rating::Good).stability;
        assert!(s > 2.0 && s < 6.0, "{s}");
    }

    #[test]
    fn new_card_intervals_grow_with_ease() {
        let at = |r| due_after(&schedule(None, 0.0, r), r);
        assert_eq!(at(Rating::Again), chrono::Duration::minutes(10));
        assert_eq!(at(Rating::Hard), chrono::Duration::days(1));
        assert_eq!(at(Rating::Good), chrono::Duration::days(3));
        assert!(
            at(Rating::Easy) >= chrono::Duration::days(14),
            "{:?}",
            at(Rating::Easy)
        );
        let review = Memory {
            stability: 20.0,
            difficulty: 5.0,
        };
        assert_eq!(due_after(&review, Rating::Hard), chrono::Duration::days(20));
        assert_eq!(
            due_after(&review, Rating::Again),
            chrono::Duration::minutes(10)
        );
    }

    #[test]
    fn next_state_transitions() {
        assert_eq!(next_state(CardState::New, Rating::Good), CardState::Review);
        assert_eq!(
            next_state(CardState::New, Rating::Again),
            CardState::Learning
        );
        assert_eq!(
            next_state(CardState::Learning, Rating::Good),
            CardState::Review
        );
        assert_eq!(
            next_state(CardState::Review, Rating::Again),
            CardState::Relearning
        );
        assert_eq!(
            next_state(CardState::Review, Rating::Hard),
            CardState::Review
        );
        assert_eq!(
            next_state(CardState::Relearning, Rating::Easy),
            CardState::Review
        );
    }

    #[test]
    fn preview_is_ordered() {
        let p = preview(
            Some(Memory {
                stability: 10.0,
                difficulty: 5.0,
            }),
            10.0,
        );
        assert!(p[0] < p[1] && p[1] <= p[2] && p[2] <= p[3], "{p:?}");
        // Yeni kartta da sıra korunur: Unuttum < Zor < Orta < Kolay
        let n = preview(None, 0.0);
        assert!(n[0] < n[1] && n[1] < n[2] && n[2] < n[3], "{n:?}");
    }
}
