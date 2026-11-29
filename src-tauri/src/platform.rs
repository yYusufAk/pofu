//! İşletim sistemi sinyalleri: boşta kalma süresi, ön plandaki pencere değişimi, tam ekran/sunum modu.

use std::time::Instant;

use crate::engine::delivery::Signals;

pub trait SystemSignals: Send {
    fn snapshot(&mut self) -> Signals;
}

pub struct WindowsSignals {
    last_fg: Option<isize>,
    last_change: Option<Instant>,
}

impl Default for WindowsSignals {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsSignals {
    pub fn new() -> Self {
        Self {
            last_fg: None,
            last_change: None,
        }
    }
}

#[cfg(windows)]
mod win {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME,
        QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    use crate::engine::delivery::SystemMode;

    pub fn idle_secs() -> u64 {
        let mut info = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: info geçerli ve cbSize doğru ayarlı.
        let ok = unsafe { GetLastInputInfo(&mut info) }.as_bool();
        if !ok {
            return 0;
        }
        // SAFETY: argümansız sistem çağrısı.
        let now = unsafe { GetTickCount() };
        u64::from(now.wrapping_sub(info.dwTime)) / 1000
    }

    pub fn foreground() -> isize {
        // SAFETY: argümansız sistem çağrısı.
        unsafe { GetForegroundWindow() }.0 as isize
    }

    /// Öndeki pencere bu süreçe mi (Hadi'nin kendi penceresi) ait?
    pub fn own_app_focused(fg: isize) -> bool {
        let mut pid = 0u32;
        // SAFETY: fg GetForegroundWindow'dan gelir; geçersizse pid 0 kalır.
        unsafe {
            GetWindowThreadProcessId(windows::Win32::Foundation::HWND(fg as _), Some(&mut pid))
        };
        pid != 0 && pid == std::process::id()
    }

    pub fn mode() -> SystemMode {
        // SAFETY: argümansız sistem çağrısı.
        match unsafe { SHQueryUserNotificationState() } {
            Ok(s) if s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN => SystemMode::Fullscreen,
            Ok(s) if s == QUNS_PRESENTATION_MODE => SystemMode::Presentation,
            Ok(s) if s == QUNS_QUIET_TIME => SystemMode::QuietHours,
            Ok(s) if s == QUNS_NOT_PRESENT => SystemMode::Locked,
            _ => SystemMode::Normal,
        }
    }
}

impl SystemSignals for WindowsSignals {
    #[cfg(windows)]
    fn snapshot(&mut self) -> Signals {
        #[cfg(debug_assertions)]
        if let Some(s) = crate::runtime::sandbox::signals() {
            return s;
        }
        let fg = win::foreground();
        if self.last_fg.is_some_and(|prev| prev != fg) {
            self.last_change = Some(Instant::now());
        }
        self.last_fg = Some(fg);
        Signals {
            idle_secs: win::idle_secs(),
            fg_changed_secs_ago: self.last_change.map(|t| t.elapsed().as_secs()),
            mode: win::mode(),
            own_app_focused: win::own_app_focused(fg),
        }
    }

    #[cfg(not(windows))]
    fn snapshot(&mut self) -> Signals {
        let _ = (&self.last_fg, &self.last_change);
        Signals {
            idle_secs: 30,
            fg_changed_secs_ago: None,
            mode: crate::engine::delivery::SystemMode::Normal,
            own_app_focused: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn windows_signals_snapshot_is_sane() {
        let mut s = WindowsSignals::new();
        let snap = s.snapshot();
        assert!(snap.idle_secs < 60 * 60 * 24 * 30);
        assert_eq!(snap.fg_changed_secs_ago, None);
        let again = s.snapshot();
        assert!(again.idle_secs < 60 * 60 * 24 * 30);
    }
}
