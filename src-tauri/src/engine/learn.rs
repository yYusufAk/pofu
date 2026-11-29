//! Öğrenen saatler: pop-up'lara verilen cevaplardan "hangi saatte, hangi zorlukta işe başlanıyor" tahmini.
//!
//! Her (kalkıştan itibaren saat dilimi × zorluk) için Beta tahmini tutulur. Önsel, gün haritasının uyumundan gelir ve
//! kullanıcının genel başlama oranıyla ölçeklenir; böylece genelde çok erteleyen biri cezalandırılmaz, sadece saatler
//! birbirine göre karşılaştırılır. Eski kayıtların etkisi 30 günde yarıya iner.

use std::collections::HashSet;

use chrono::NaiveDate;

use crate::domain::{DayProfile, Difficulty};
use crate::engine::daymap::{Window, awake_len, peak_range, spans};
use crate::engine::score::fit;

pub const SLOTS: usize = 24;
/// Bu kadar günden eski kayıtlara bakılmaz.
pub const HISTORY_DAYS: i64 = 120;
const PRIOR_STRENGTH: f64 = 6.0;
const HALF_LIFE_DAYS: f64 = 30.0;
/// Komşu saat dilimine ve diğer zorluklara sızan bilgi.
const NEIGHBOR: f64 = 0.5;
const OTHER_DIFFICULTY: f64 = 0.3;
const MULT_MIN: f64 = 0.6;
const MULT_MAX: f64 = 1.5;
/// Zirve penceresinin en fazla kayması ve bunun için gereken en az kanıt.
pub const MAX_SHIFT_MIN: i32 = 120;
const SHIFT_STEP_MIN: i32 = 30;
const MIN_EVIDENCE: f64 = 15.0;
const MIN_DAYS: usize = 7;
const MIN_GAIN: f64 = 0.05;

const DIFFICULTIES: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub at: i64,
    /// Kalkıştan itibaren kaçıncı saat (0–23).
    pub slot: usize,
    pub difficulty: Difficulty,
    pub success: bool,
    /// 1 = pop-up cevabı; kendiliğinden başlanan işler daha az sayılır.
    pub weight: f64,
    pub day: NaiveDate,
}

#[derive(Clone, Debug)]
pub struct Learned {
    success: [[f64; 3]; SLOTS],
    total: [[f64; 3]; SLOTS],
    prior: [[f64; 3]; SLOTS],
    /// Kullanıcının genel başlama oranı / beklenen oran.
    global: f64,
    evidence: f64,
    days: usize,
}

fn index(d: Difficulty) -> usize {
    d as usize - 1
}

/// Gün haritasına göre beklenen başarı (öğrenilmiş kayma olmadan).
fn prior_table(p: &DayProfile) -> [[f64; 3]; SLOTS] {
    let base = DayProfile {
        learned_shift_min: 0,
        ..p.clone()
    };
    let map = spans(&base);
    std::array::from_fn(|slot| {
        let minute = u16::try_from(slot * 60 + 30).unwrap_or(0);
        let window = map
            .iter()
            .find(|s| minute >= s.start && minute < s.end)
            .map_or(Window::Quiet, |s| s.window);
        DIFFICULTIES.map(|d| 0.25 + 0.5 * fit(window, d, None))
    })
}

impl Learned {
    pub fn build(events: &[Event], p: &DayProfile, now: i64) -> Self {
        let prior = prior_table(p);
        let mut success = [[0.0; 3]; SLOTS];
        let mut total = [[0.0; 3]; SLOTS];
        let (mut got, mut expected, mut evidence) = (0.0, 0.0, 0.0);
        let mut days = HashSet::new();
        for e in events {
            let age = (now - e.at).max(0) as f64 / 86_400.0;
            let w = e.weight * 0.5_f64.powf(age / HALF_LIFE_DAYS);
            let x = if e.success { w } else { 0.0 };
            let d = index(e.difficulty);
            got += x;
            expected += w * prior[e.slot % SLOTS][d];
            for (offset, near) in [(0, 1.0), (1, NEIGHBOR), (SLOTS - 1, NEIGHBOR)] {
                let slot = (e.slot + offset) % SLOTS;
                for j in 0..3 {
                    let k = near * if j == d { 1.0 } else { OTHER_DIFFICULTY };
                    success[slot][j] += x * k;
                    total[slot][j] += w * k;
                }
            }
            if e.difficulty != Difficulty::Easy {
                evidence += w;
            }
            days.insert(e.day);
        }
        let global = ((PRIOR_STRENGTH + got) / (PRIOR_STRENGTH + expected)).clamp(0.2, 1.6);
        Self {
            success,
            total,
            prior,
            global,
            evidence,
            days: days.len(),
        }
    }

    fn base(&self, slot: usize, d: usize) -> f64 {
        (self.prior[slot][d] * self.global).clamp(0.02, 0.95)
    }

    fn estimate(&self, slot: usize, d: usize) -> f64 {
        (PRIOR_STRENGTH * self.base(slot, d) + self.success[slot][d])
            / (PRIOR_STRENGTH + self.total[slot][d])
    }

    /// Bu saatte bu zorlukta işe başlama eğilimi, beklenene göre (1 = normal).
    pub fn multiplier(&self, minute_since_wake: u16, d: Difficulty) -> f64 {
        let slot = usize::from(minute_since_wake) / 60 % SLOTS;
        let d = index(d);
        (self.estimate(slot, d) / self.base(slot, d)).clamp(MULT_MIN, MULT_MAX)
    }

    /// Zirve penceresi (ve ona bağlı pencereler) kaç dakika kaysın? Yeterli kanıt yoksa 0.
    pub fn best_shift(&self, p: &DayProfile) -> i16 {
        if self.evidence < MIN_EVIDENCE || self.days < MIN_DAYS {
            return 0;
        }
        let (start, end) = peak_range(&p.chronotype);
        let last = i32::from(awake_len(p)) - 120;
        let value = |shift: i32| {
            let minutes: Vec<i32> = ((start + shift)..(end + shift)).step_by(15).collect();
            let sum: f64 = minutes
                .iter()
                .map(|m| {
                    let slot =
                        usize::try_from(m.div_euclid(60).rem_euclid(SLOTS as i32)).unwrap_or(0);
                    f64::midpoint(
                        self.estimate(slot, index(Difficulty::Medium)),
                        self.estimate(slot, index(Difficulty::Hard)),
                    )
                })
                .sum();
            sum / minutes.len().max(1) as f64
        };
        let cost = |shift: i32| 0.01 * f64::from(shift.abs() / SHIFT_STEP_MIN);
        let now = value(0);
        let best = (-MAX_SHIFT_MIN..=MAX_SHIFT_MIN)
            .step_by(SHIFT_STEP_MIN as usize)
            .filter(|s| start + s >= 0 && end + s <= last)
            .map(|s| (s, value(s) - cost(s)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((s, v)) if v - now >= MIN_GAIN => i16::try_from(s).unwrap_or(0),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Chronotype;
    use crate::engine::daymap::tests::p;

    const NOW: i64 = 1_795_950_000;
    const DAY: i64 = 86_400;

    fn prof() -> DayProfile {
        p("08:00", "00:00", Chronotype::Neither)
    }

    fn ev(days_ago: i64, slot: usize, d: Difficulty, success: bool) -> Event {
        Event {
            at: NOW - days_ago * DAY,
            slot,
            difficulty: d,
            success,
            weight: 1.0,
            day: chrono::DateTime::from_timestamp(NOW - days_ago * DAY, 0)
                .unwrap()
                .date_naive(),
        }
    }

    #[test]
    fn no_data_means_no_change() {
        let l = Learned::build(&[], &prof(), NOW);
        for m in (0..1440).step_by(60) {
            for d in DIFFICULTIES {
                assert!((l.multiplier(m, d) - 1.0).abs() < 1e-9);
            }
        }
        assert_eq!(l.best_shift(&prof()), 0);
    }

    #[test]
    fn hours_that_work_go_up_and_hours_that_do_not_go_down() {
        let mut e = Vec::new();
        for i in 0..14 {
            e.push(ev(i, 9, Difficulty::Medium, true));
            e.push(ev(i, 3, Difficulty::Medium, false));
        }
        let l = Learned::build(&e, &prof(), NOW);
        assert!(l.multiplier(9 * 60, Difficulty::Medium) > 1.15);
        assert!(l.multiplier(3 * 60, Difficulty::Medium) < 0.75);
        // Komşu saat ve diğer zorluk da biraz etkilenir, uzak saat etkilenmez
        let near = l.multiplier(10 * 60, Difficulty::Medium);
        assert!(near > 1.02 && near < l.multiplier(9 * 60, Difficulty::Medium));
        assert!(l.multiplier(3 * 60, Difficulty::Hard) < 1.0);
        assert!((l.multiplier(14 * 60, Difficulty::Medium) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn someone_who_postpones_everywhere_is_not_silenced() {
        let mut e = Vec::new();
        for i in 0..20 {
            for slot in 1..14 {
                // Her saatte 5'te 1 başlıyor
                e.push(ev(i, slot, Difficulty::Easy, (i + slot as i64) % 5 == 0));
            }
        }
        let l = Learned::build(&e, &prof(), NOW);
        let avg = (2..13)
            .map(|h| l.multiplier(h * 60, Difficulty::Easy))
            .sum::<f64>()
            / 11.0;
        assert!((0.8..1.25).contains(&avg), "{avg}");
    }

    #[test]
    fn old_answers_fade() {
        let recent: Vec<Event> = (0..10).map(|i| ev(i, 9, Difficulty::Hard, false)).collect();
        let old: Vec<Event> = (90..100)
            .map(|i| ev(i, 9, Difficulty::Hard, false))
            .collect();
        let r = Learned::build(&recent, &prof(), NOW).multiplier(9 * 60, Difficulty::Hard);
        let o = Learned::build(&old, &prof(), NOW).multiplier(9 * 60, Difficulty::Hard);
        assert!(r < o, "{r} {o}");
        assert!(r >= MULT_MIN && o <= MULT_MAX);
    }

    #[test]
    fn peak_moves_towards_the_hours_that_work_within_two_hours() {
        let mut e = Vec::new();
        for i in 0..21 {
            // Zirvede (2,5–5,5. saat) hep erteliyor, 6–8. saatlerde başlıyor
            for slot in [3, 4] {
                e.push(ev(i, slot, Difficulty::Hard, false));
            }
            for slot in [6, 7] {
                e.push(ev(i, slot, Difficulty::Hard, true));
            }
        }
        let shift = Learned::build(&e, &prof(), NOW).best_shift(&prof());
        assert!((60..=120).contains(&shift), "{shift}");
        // Ters yönde de
        let mut e = Vec::new();
        for i in 0..21 {
            e.push(ev(i, 5, Difficulty::Hard, false));
            e.push(ev(i, 4, Difficulty::Hard, false));
            e.push(ev(i, 1, Difficulty::Hard, true));
            e.push(ev(i, 2, Difficulty::Hard, true));
        }
        let shift = Learned::build(&e, &prof(), NOW).best_shift(&prof());
        assert!((-120..=-30).contains(&shift), "{shift}");
    }

    #[test]
    fn too_little_evidence_does_not_move_the_map() {
        // Çok kayıt ama 3 gün
        let mut e = Vec::new();
        for i in 0..3 {
            for _ in 0..8 {
                e.push(ev(i, 3, Difficulty::Hard, false));
                e.push(ev(i, 7, Difficulty::Hard, true));
            }
        }
        assert_eq!(Learned::build(&e, &prof(), NOW).best_shift(&prof()), 0);
        // Çok gün ama az kayıt
        let e: Vec<Event> = (0..10).map(|i| ev(i, 7, Difficulty::Hard, true)).collect();
        assert_eq!(Learned::build(&e, &prof(), NOW).best_shift(&prof()), 0);
    }
}
