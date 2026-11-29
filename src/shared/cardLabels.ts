/** Türkçe karakter ve büyük/küçük harf farkını yok sayan anahtar: "İngilizce" → "ingilizce", "Çince" → "cince". */
export function foldKey(s: string): string {
  return s
    .trim()
    .replace(/[İIı]/g, "i")
    .toLowerCase()
    .replace(/ç/g, "c")
    .replace(/ğ/g, "g")
    .replace(/ö/g, "o")
    .replace(/ş/g, "s")
    .replace(/ü/g, "u");
}

/**
 * Kategori bir dilse kutunun adı ("İngilizcesi"), değilse null ("Soru / Cevap" kullanılır).
 * `langs`: tr.json'daki `memory.langs` (katlanmış ad → iyelikli ad).
 */
export function languageLabel(deck: string, langs: Record<string, string>): string | null {
  const words = foldKey(deck).split(/[\s/()-]+/);
  for (const w of words) if (langs[w]) return langs[w];
  return null;
}
