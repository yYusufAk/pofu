import { foldKey } from "./cardLabels";
import type { Rating } from "./types";

export type Verdict = "correct" | "close" | "wrong" | "empty";

/** Büyük/küçük harf, Türkçe karakter, aksan, noktalama ve parantez içi açıklama farkı yok sayılır. */
export function normalizeAnswer(s: string): string {
  return foldKey(s.replace(/\([^)]*\)/g, " "))
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^\p{L}\p{N}\s%]/gu, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/** İngilizce'de baştaki "to / the / a / an" cevabı değiştirmez. */
const bare = (s: string) => s.replace(/^(?:to|the|an?)\s+(?=\S)/, "");

/** "ertelemek / oyalanmak", "elma; alma" gibi cevaplarda her seçenek tek başına da doğrudur. */
function alternatives(expected: string): string[] {
  const parts = expected.replace(/\([^)]*\)/g, " ").split(/[/;,]|\s(?:veya|ya da|or)\s/i);
  return [...new Set([expected, ...parts].map((p) => bare(normalizeAnswer(p))).filter(Boolean))];
}

/** Düzenleme uzaklığı (Levenshtein). */
export function distance(a: string, b: string): number {
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    for (let j = 1; j <= b.length; j++) row[j] = Math.min(prev[j] + 1, row[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    prev = row;
  }
  return prev[b.length];
}

/** Yazım hatası sayılabilecek harf farkı: kısa kelimede az, uzunda biraz daha çok. */
const tolerance = (len: number) => (len <= 3 ? 0 : len <= 5 ? 1 : len <= 9 ? 2 : Math.floor(len / 4));

function wordOverlap(a: string, b: string): number {
  const x = new Set(a.split(" "));
  const y = new Set(b.split(" "));
  const common = [...x].filter((w) => y.has(w)).length;
  return common / Math.max(x.size, y.size);
}

export function checkAnswer(typed: string, expected: string): Verdict {
  const t = bare(normalizeAnswer(typed));
  if (!t) return "empty";
  const options = alternatives(expected);
  if (options.includes(t)) return "correct";
  const close = options.some((o) => distance(t, o) <= tolerance(o.length) || (o.includes(" ") && wordOverlap(t, o) >= 0.6));
  return close ? "close" : "wrong";
}

/** Cevaba göre önerilen puan; karar yine kullanıcıda. */
export function suggestedRating(v: Verdict): Rating {
  return v === "correct" ? "good" : v === "close" ? "hard" : "again";
}
