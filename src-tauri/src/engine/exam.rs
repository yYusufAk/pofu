//! Sınav tarihi: sınav günü hatırlama olasılığı yüksek olsun diye tekrar vadesini (yalnızca) öne çeker.
//!
//! Dayanak: FSRS'in güç yasalı unutma eğrisi R(t,S). Sıradaki vade sınavdan sonraya düşüyorsa ve bu hâliyle
//! sınavda hatırlama %95'in altındaysa, sınavdan önce bir tekrar daha planlanır. O tekrarın günü, "Orta" cevabından
//! sonra sınavda %95'i sağlayan ilk gün ile sınavdan bir gün öncesi arasına kart kart yayılır (hepsi son güne yığılmasın).

use crate::engine::fsrs::{Memory, Rating, retrievability, schedule};

/// Sınav günü için hedef hatırlama olasılığı.
pub const EXAM_RETENTION: f64 = 0.95;
/// Yeni kartlar sınavdan en geç bu kadar gün önce tanıtılmış olsun.
const NEW_CARDS_DONE_BEFORE_DAYS: i64 = 2;

/// Sıradaki tekrar kaç gün sonra olsun?
/// - `since_review`: son cevaptan bu yana geçen gün (az önce cevaplandıysa 0)
/// - `normal`: FSRS'in verdiği vade (bugünden itibaren gün; gecikmişse ≤ 0)
/// - `exam_in`: sınava kalan gün (kesirli)
/// - `spread`: 0–1, karta özgü sabit sayı (yükü günlere yayar)
pub fn interval_days(
    mem: Memory,
    since_review: f64,
    normal: f64,
    exam_in: f64,
    spread: f64,
) -> f64 {
    // Sınav geçmiş ya da sıradaki tekrar zaten sınavdan önce: FSRS'e dokunma.
    if exam_in <= 0.0 || normal < exam_in {
        return normal;
    }
    if retrievability(since_review + exam_in, mem.stability) >= EXAM_RETENTION {
        return normal;
    }
    let last_day = (exam_in - 1.0).floor();
    if last_day < 1.0 {
        // Sınav bir-iki gün içinde: arada bir kez daha bak.
        return exam_in / 2.0;
    }
    let enough = |t: f64| {
        let s = schedule(Some(mem), since_review + t, Rating::Good).stability;
        retrievability(exam_in - t, s) >= EXAM_RETENTION
    };
    let mut first = 1.0;
    while first < last_day && !enough(first) {
        first += 1.0;
    }
    (first + spread.clamp(0.0, 0.999) * (last_day - first + 1.0)).floor()
}

/// Bugün bu kategoriden kaç yeni kart tanıtılmalı (bugün tanıtılmış olanlar dahil toplam hedef).
pub fn new_cards_goal(unseen_at_day_start: u32, days_left: i64) -> u32 {
    let days = (days_left - NEW_CARDS_DONE_BEFORE_DAYS).max(1);
    let days = u32::try_from(days).unwrap_or(1);
    unseen_at_day_start.div_ceil(days)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::fsrs::next_interval_days;

    fn mem(s: f64) -> Memory {
        Memory {
            stability: s,
            difficulty: 5.0,
        }
    }

    /// Verilen plana uyulursa sınavda hatırlama olasılığı.
    fn at_exam(m: Memory, t: f64, exam_in: f64) -> f64 {
        let s = schedule(Some(m), t, Rating::Good).stability;
        retrievability(exam_in - t, s)
    }

    #[test]
    fn nothing_changes_when_the_next_review_is_before_the_exam() {
        assert_eq!(interval_days(mem(3.0), 0.0, 3.0, 16.0, 0.5), 3.0);
        assert_eq!(interval_days(mem(3.0), 5.0, -2.0, 16.0, 0.5), -2.0);
        // Sınav geçtiyse normal
        assert_eq!(interval_days(mem(3.0), 0.0, 30.0, -1.0, 0.5), 30.0);
    }

    #[test]
    fn strong_cards_need_no_extra_review() {
        // S=100, 10 gün sonra sınav: R ≈ 0,99
        assert_eq!(interval_days(mem(100.0), 0.0, 100.0, 10.0, 0.5), 100.0);
    }

    #[test]
    fn a_review_is_added_before_the_exam_and_reaches_the_target() {
        let m = mem(20.0);
        let normal = next_interval_days(m.stability);
        for spread in [0.0, 0.3, 0.7, 0.99] {
            let t = interval_days(m, 0.0, normal, 13.0, spread);
            assert!((1.0..=12.0).contains(&t), "{t}");
            assert!(at_exam(m, t, 13.0) >= EXAM_RETENTION, "t={t}");
        }
        // Yayılım gerçekten farklı günlere dağıtır
        let a = interval_days(m, 0.0, normal, 13.0, 0.0);
        let b = interval_days(m, 0.0, normal, 13.0, 0.99);
        assert!(b > a, "{a} {b}");
        assert_eq!(b, 12.0);
    }

    #[test]
    fn it_never_postpones() {
        for s in [0.5, 2.0, 8.0, 30.0, 120.0] {
            for exam in [0.5, 1.5, 3.0, 9.0, 40.0] {
                for spread in [0.0, 0.5, 0.99] {
                    let normal = next_interval_days(s);
                    let t = interval_days(mem(s), 0.0, normal, exam, spread);
                    assert!(t <= normal + 1e-9, "s={s} exam={exam}: {t} > {normal}");
                    assert!(t > 0.0);
                }
            }
        }
    }

    #[test]
    fn exam_tomorrow_gets_one_more_look_before_it() {
        let t = interval_days(mem(1.18), 0.0, 1.0, 0.9, 0.5);
        assert!(t > 0.0 && t < 0.9, "{t}");
    }

    #[test]
    fn new_cards_finish_two_days_early() {
        assert_eq!(new_cards_goal(140, 16), 10);
        assert_eq!(new_cards_goal(141, 16), 11);
        assert_eq!(new_cards_goal(30, 2), 30);
        assert_eq!(new_cards_goal(30, 0), 30);
        assert_eq!(new_cards_goal(0, 10), 0);
    }
}
