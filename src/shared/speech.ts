import { speakEnglish } from "./api";

const TURKISH = /[çğıöşüÇĞİÖŞÜ]/;

/** İngilizce okunur; sadece Türkçe'ye özgü harf içeren metin Türkçe okunur. */
export function detectLang(text: string): "en-US" | "tr-TR" {
  return TURKISH.test(text) ? "tr-TR" : "en-US";
}

/** Dile uyan ses: önce tam eşleşme (en-US), sonra aynı dilin başka türü (en-GB). Yoksa undefined. */
export function pickVoice<V extends { lang: string }>(voices: V[], lang: string): V | undefined {
  const base = lang.split("-")[0];
  return voices.find((v) => v.lang === lang) ?? voices.find((v) => v.lang.split(/[-_]/)[0] === base);
}

function speakInPage(text: string, lang: string, voice?: SpeechSynthesisVoice): void {
  const u = new SpeechSynthesisUtterance(text);
  u.lang = lang;
  if (voice) u.voice = voice;
  window.speechSynthesis.speak(u);
}

/**
 * Metni okur. WebView2'de İngilizce ses yoksa İngilizce metin Türkçe sesle okunmasın diye Windows'un kendi
 * İngilizce sesi (Rust tarafı) kullanılır. O da yoksa sessiz kalınır.
 */
export function speak(text: string): void {
  if (typeof window === "undefined" || !("speechSynthesis" in window)) return;
  const lang = detectLang(text);
  const voice = pickVoice(window.speechSynthesis.getVoices(), lang);
  window.speechSynthesis.cancel();
  if (lang === "en-US" && !voice) {
    void speakEnglish(text).catch(() => undefined);
    return;
  }
  // Önceki İngilizce okuma sürüyorsa kesilsin.
  void speakEnglish("").catch(() => undefined);
  speakInPage(text, lang, voice);
}
