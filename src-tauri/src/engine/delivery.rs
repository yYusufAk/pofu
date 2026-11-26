//! Kırılma noktası farkındalıklı teslim: pop-up'ı kullanıcı bir işten diğerine geçerken göster.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemMode {
    Normal,
    Fullscreen,
    Presentation,
    QuietHours,
    /// Ekran kilitli veya kullanıcı değiştirilmiş: kimse göremez.
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signals {
    pub idle_secs: u64,
    pub fg_changed_secs_ago: Option<u64>,
    pub mode: SystemMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    ShowNow,
    Wait,
    Hold,
    Away,
}

pub const AWAY_SECS: u64 = 300;
const SWITCH_WINDOW_SECS: u64 = 15;
const SHORT_IDLE_SECS: u64 = 20;
const MAX_WAIT_SECS: u64 = 600;

pub fn decide(s: &Signals, waited_secs: u64) -> Delivery {
    if s.mode == SystemMode::Locked {
        return Delivery::Away;
    }
    if s.mode != SystemMode::Normal {
        return Delivery::Hold;
    }
    if s.idle_secs >= AWAY_SECS {
        return Delivery::Away;
    }
    let switched = s
        .fg_changed_secs_ago
        .is_some_and(|a| a <= SWITCH_WINDOW_SECS);
    if switched || s.idle_secs >= SHORT_IDLE_SECS || waited_secs >= MAX_WAIT_SECS {
        return Delivery::ShowNow;
    }
    Delivery::Wait
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(idle: u64, fg: Option<u64>, mode: SystemMode) -> Signals {
        Signals {
            idle_secs: idle,
            fg_changed_secs_ago: fg,
            mode,
        }
    }

    #[test]
    fn fullscreen_holds() {
        assert_eq!(
            decide(&sig(30, Some(1), SystemMode::Fullscreen), 0),
            Delivery::Hold
        );
        assert_eq!(
            decide(&sig(30, Some(1), SystemMode::Presentation), 9999),
            Delivery::Hold
        );
        assert_eq!(
            decide(&sig(30, Some(1), SystemMode::QuietHours), 0),
            Delivery::Hold
        );
    }

    #[test]
    fn away_after_5_min_idle() {
        assert_eq!(
            decide(&sig(300, None, SystemMode::Normal), 0),
            Delivery::Away
        );
        assert_eq!(
            decide(&sig(299, None, SystemMode::Normal), 0),
            Delivery::ShowNow
        );
    }

    #[test]
    fn shows_on_app_switch() {
        assert_eq!(
            decide(&sig(2, Some(5), SystemMode::Normal), 0),
            Delivery::ShowNow
        );
        assert_eq!(
            decide(&sig(2, Some(15), SystemMode::Normal), 0),
            Delivery::ShowNow
        );
    }

    #[test]
    fn shows_on_short_idle() {
        assert_eq!(
            decide(&sig(25, None, SystemMode::Normal), 0),
            Delivery::ShowNow
        );
        assert_eq!(
            decide(&sig(20, None, SystemMode::Normal), 0),
            Delivery::ShowNow
        );
    }

    #[test]
    fn waits_while_typing() {
        assert_eq!(
            decide(&sig(1, Some(120), SystemMode::Normal), 60),
            Delivery::Wait
        );
        assert_eq!(
            decide(&sig(19, Some(16), SystemMode::Normal), 599),
            Delivery::Wait
        );
    }

    #[test]
    fn locked_screen_is_away() {
        assert_eq!(
            decide(&sig(25, Some(1), SystemMode::Locked), 0),
            Delivery::Away
        );
        assert_eq!(
            decide(&sig(0, None, SystemMode::Locked), 9999),
            Delivery::Away
        );
    }

    #[test]
    fn bounded_deferral_after_10_min() {
        assert_eq!(
            decide(&sig(1, Some(900), SystemMode::Normal), 600),
            Delivery::ShowNow
        );
    }
}
