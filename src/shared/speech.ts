const TURKISH = /[çğıöşüÇĞİÖŞÜ]/;

/** Türkçe'ye özgü harf varsa Türkçe, yoksa İngilizce okunur (kartların ön yüzü çoğunlukla İngilizce). */
export function detectLang(text: string): "en-US" | "tr-TR" {
  return TURKISH.test(text) ? "tr-TR" : "en-US";
}

/** Windows'un yerleşik sesleriyle (WebView2 Web Speech) metni okur; ses yoksa sessizce hiçbir şey yapmaz. */
export function speak(text: string): void {
  if (typeof window === "undefined" || !("speechSynthesis" in window)) return;
  const u = new SpeechSynthesisUtterance(text);
  u.lang = detectLang(text);
  const voice = window.speechSynthesis.getVoices().find((v) => v.lang === u.lang);
  if (voice) u.voice = voice;
  window.speechSynthesis.cancel();
  window.speechSynthesis.speak(u);
}
