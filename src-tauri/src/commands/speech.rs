use crate::error::AppResult;

/// Metni yerleşik İngilizce sesle okur (ses motorunun açılışı arayüzü bekletmesin diye async).
#[tauri::command]
pub async fn speak_english(text: String) -> AppResult<()> {
    crate::runtime::speech::speak_english(&text)
}
