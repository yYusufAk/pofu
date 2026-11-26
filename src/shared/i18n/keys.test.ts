import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import tr from "./tr.json";

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) return files(p);
    return /\.tsx?$/.test(n) && !/\.test\.tsx?$/.test(n) ? [p] : [];
  });
}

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
  for (const f of files(join(__dirname, "..", ".."))) {
    const src = readFileSync(f, "utf-8");
    for (const m of src.matchAll(/\bt\(\s*"([a-zA-Z0-9_.]+)"/g)) {
      if (!has(m[1])) missing.push(`${m[1]}  (${f.split(/[\\/]src[\\/]/)[1]})`);
    }
  }
  expect(missing).toEqual([]);
});
