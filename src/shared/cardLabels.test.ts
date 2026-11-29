import { expect, test } from "vitest";
import { languageLabel } from "./cardLabels";
import tr from "./i18n/tr.json";

const langs = tr.memory.langs as Record<string, string>;

test("language categories name the box after the language", () => {
  expect(languageLabel("İngilizce", langs)).toBe("İngilizcesi");
  expect(languageLabel("ingilizce", langs)).toBe("İngilizcesi");
  expect(languageLabel("INGILIZCE kelimeler", langs)).toBe("İngilizcesi");
  expect(languageLabel("Çince", langs)).toBe("Çincesi");
  expect(languageLabel("Rusça", langs)).toBe("Rusçası");
});

test("other categories use question / answer", () => {
  expect(languageLabel("Biyoloji", langs)).toBeNull();
  expect(languageLabel("Genel", langs)).toBeNull();
  expect(languageLabel("Türkçe", langs)).toBeNull();
  expect(languageLabel("Bahçe", langs)).toBeNull();
});
