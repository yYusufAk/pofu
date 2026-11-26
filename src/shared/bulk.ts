export type ParsedCard = { kind: "qa"; front: string; back: string } | { kind: "exposure"; front: string };

const MAX_LEN = 500;
// Öncelik sırası: boşluklu tire (well-known gibi kelimeler bölünmesin), tab, iki nokta, noktalı virgül.
const SEPARATORS = [" - ", " – ", "\t", ":", ";"];
const ONLY_SEPARATORS = /^[\s\-–:;]*$/;

const cut = (s: string) => s.trim().slice(0, MAX_LEN);

/** Ayracın satırdaki yeri. İki nokta, "https://" ya da "14:30" içindeyse ayraç sayılmaz. */
function findSeparator(raw: string, sep: string): number {
  if (sep !== ":") return raw.indexOf(sep);
  for (let i = raw.indexOf(":"); i >= 0; i = raw.indexOf(":", i + 1)) {
    const url = raw.startsWith("//", i + 1);
    const clock = /\d/.test(raw[i - 1] ?? "") && /\d/.test(raw[i + 1] ?? "");
    if (!url && !clock) return i;
  }
  return -1;
}

function parseLine(raw: string): ParsedCard | null {
  const line = raw.trim();
  if (ONLY_SEPARATORS.test(line)) return null;
  for (const sep of SEPARATORS) {
    const i = findSeparator(raw, sep);
    if (i < 0) continue;
    const front = cut(raw.slice(0, i));
    const back = cut(raw.slice(i + sep.length));
    if (front && back) return { kind: "qa", front, back };
    break;
  }
  return { kind: "exposure", front: cut(line) };
}

/** Her satır bir kart: "ön - arka" soru-cevap, ayraçsız satır hatırlatma kartı. Boş satırlar atlanır. */
export function parseBulk(text: string): ParsedCard[] {
  return text
    .split(/\r?\n/)
    .map(parseLine)
    .filter((c): c is ParsedCard => c !== null);
}

export function summarize(cards: ParsedCard[]): { qa: number; exposure: number } {
  return {
    qa: cards.filter((c) => c.kind === "qa").length,
    exposure: cards.filter((c) => c.kind === "exposure").length,
  };
}
