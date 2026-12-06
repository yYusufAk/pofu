//! Pofu'nun eski adı "Hadi" idi. Eski adla kalmış kayıtları yeni ada taşır.
//!
//! Veri klasörü (com.hadi.app), veritabanı dosyası ve yedek biçimi bilerek eski adla kaldı:
//! değişirse mevcut kullanıcının verisi ve eski yedekleri okunamaz.

/// Otomatik başlatma kaydının eski adı.
pub const LEGACY_NAME: &str = "Hadi";

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// HKCU altındaki `key` anahtarından `name` değerini siler. Değer vardıysa true döner.
#[cfg(windows)]
pub fn take_run_value(key: &str, name: &str) -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyValueW};
    use windows::core::HSTRING;
    // SAFETY: dizgiler HSTRING ile sıfır sonlu; anahtar yoksa çağrı hata kodu döner.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) }
        .is_ok()
}

#[cfg(not(windows))]
pub fn take_run_value(_key: &str, _name: &str) -> bool {
    false
}

/// Eski "Hadi" otomatik başlatma kaydı varsa siler; vardıysa true.
pub fn take_legacy_autostart() -> bool {
    take_run_value(RUN_KEY, LEGACY_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn takes_value_once_and_reports_whether_it_existed() {
        use windows::Win32::System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RegDeleteTreeW, RegSetKeyValueW,
        };
        use windows::core::HSTRING;

        let key = format!(r"Software\PofuTest-{}", uuid::Uuid::now_v7());
        let data: Vec<u16> = "x\0".encode_utf16().collect();
        // SAFETY: data geçerli bir UTF-16 tamponu; boyut bayt cinsinden.
        let set = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(&key),
                &HSTRING::from(LEGACY_NAME),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        };
        assert!(set.is_ok());

        let first = take_run_value(&key, LEGACY_NAME);
        let second = take_run_value(&key, LEGACY_NAME);
        // SAFETY: yalnızca bu testin oluşturduğu anahtarı siler.
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&key)) };

        assert!(first, "var olan değer silinip true dönmeli");
        assert!(!second, "değer artık yok, false dönmeli");
    }
}
