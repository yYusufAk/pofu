import { expect, test } from "vitest";
import tr from "./tr.json";

// Bütün kaynak dosyalar düz metin olarak (testler hariç).
const sources = import.meta.glob(["../../**/*.{ts,tsx}", "!../../**/*.test.{ts,tsx}"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;

function has(key: string): boolean {
  let node: unknown = tr;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null) return false;
    const obj = node as Record<string, unknown>;
    // i18next çoğulları: count ile çağrılan anahtar key_one/key_other olarak durur
    if (!(part in obj) && !(`${part}_one` in obj) && !(`${part}_other` in obj)) return false;
    node = obj[part] ?? obj[`${part}_other`];
  }
  return true;
}

test("every literal t() key exists in tr.json", () => {
  const missing: string[] = [];
  expect(Object.keys(sources).length).toBeGreaterThan(20);
  for (const [f, src] of Object.entries(sources)) {
    for (const m of src.matchAll(/\bt\(\s*"([a-zA-Z0-9_.]+)"/g)) {
      if (!has(m[1])) missing.push(`${m[1]}  (${f})`);
    }
  }
  expect(missing).toEqual([]);
});

// Şablonla üretilen anahtarlar (t(`a.${x}`)) yukarıdaki taramaya görünmez; burada açıkça listelenir.
test("dynamic keys exist", () => {
  const dynamic = [
    ...["incomplete", "invalid", "past"].map((e) => `datePanel.${e}`),
    ...["easy", "medium", "hard"].map((d) => `difficulty.${d}`),
    ...["today", "tomorrow", "thisWeek", "pick"].map((c) => `due.${c}`),
    ...["warmUp", "peak", "neutral", "dip", "secondWind", "windDown", "quiet"].map((w) => `window.${w}`),
    ...["calm", "balanced", "insistent"].map((i) => `onboarding.${i}`),
    ...["qa", "exposure"].flatMap((k) => [`memory.listKinds.${k}`, `memory.listEmpty.${k}`]),
    ...["auto", "manual", "before"].map((k) => `settings.backup.kinds.${k}`),
    ...["newer", "notOurs", "damaged", "failed"].map((k) => `settings.backup.errors.${k}`),
    ...["correct", "close", "wrong", "empty"].map((v) => `review.verdict.${v}`),
    ...["again", "hard", "good", "easy"].map((r) => `review.ratings.${r}`),
    ...["system", "light", "dark"].map((th) => `settings.feel.themes.${th}`),
    ...["today", "reminders", "memory", "progress", "settings"].map((n) => `nav.${n}`),
  ];
  expect(dynamic.filter((k) => !has(k))).toEqual([]);
});
