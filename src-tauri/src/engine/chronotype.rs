//! Azaltılmış Sabahçılık-Akşamcılık Anketi (rMEQ, Adan & Almirall 1991).

use crate::domain::Chronotype;
use crate::error::{AppError, AppResult};

/// UI her maddenin puanını gönderir; burada aralıklar doğrulanıp toplanır (4–25).
pub fn rmeq_score(answers: [u8; 5]) -> AppResult<u8> {
    let valid = (1..=5).contains(&answers[0])
        && (1..=4).contains(&answers[1])
        && (1..=5).contains(&answers[2])
        && (1..=5).contains(&answers[3])
        && matches!(answers[4], 0 | 2 | 4 | 6);
    if !valid {
        return Err(AppError::Validation("rmeq".into()));
    }
    Ok(answers.iter().sum())
}

pub fn classify(score: u8) -> Chronotype {
    match score {
        0..=7 => Chronotype::DefinitelyEvening,
        8..=11 => Chronotype::ModeratelyEvening,
        12..=17 => Chronotype::Neither,
        18..=21 => Chronotype::ModeratelyMorning,
        _ => Chronotype::DefinitelyMorning,
    }
}

/// Zirve, düşüş ve ikinci dalga pencerelerinin kayması (dakika).
pub fn peak_shift_min(c: &Chronotype) -> i32 {
    match c {
        Chronotype::DefinitelyMorning => -60,
        Chronotype::ModeratelyMorning => -30,
        Chronotype::Neither => 0,
        Chronotype::ModeratelyEvening => 90,
        Chronotype::DefinitelyEvening => 120,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Chronotype;

    #[test]
    fn rmeq_score_sums_and_validates() {
        assert_eq!(rmeq_score([5, 4, 5, 5, 6]).unwrap(), 25);
        assert_eq!(rmeq_score([1, 1, 1, 1, 0]).unwrap(), 4);
        assert!(rmeq_score([6, 1, 1, 1, 0]).is_err());
        assert!(rmeq_score([1, 5, 1, 1, 0]).is_err());
        assert!(rmeq_score([1, 1, 1, 1, 3]).is_err());
        assert!(rmeq_score([0, 1, 1, 1, 0]).is_err());
    }

    #[test]
    fn chronotype_bands() {
        assert_eq!(classify(4), Chronotype::DefinitelyEvening);
        assert_eq!(classify(7), Chronotype::DefinitelyEvening);
        assert_eq!(classify(8), Chronotype::ModeratelyEvening);
        assert_eq!(classify(11), Chronotype::ModeratelyEvening);
        assert_eq!(classify(12), Chronotype::Neither);
        assert_eq!(classify(17), Chronotype::Neither);
        assert_eq!(classify(18), Chronotype::ModeratelyMorning);
        assert_eq!(classify(21), Chronotype::ModeratelyMorning);
        assert_eq!(classify(22), Chronotype::DefinitelyMorning);
        assert_eq!(classify(25), Chronotype::DefinitelyMorning);
    }

    #[test]
    fn peak_shift_by_chronotype() {
        assert_eq!(peak_shift_min(&Chronotype::DefinitelyMorning), -60);
        assert_eq!(peak_shift_min(&Chronotype::ModeratelyMorning), -30);
        assert_eq!(peak_shift_min(&Chronotype::Neither), 0);
        assert_eq!(peak_shift_min(&Chronotype::ModeratelyEvening), 90);
        assert_eq!(peak_shift_min(&Chronotype::DefinitelyEvening), 120);
    }
}
