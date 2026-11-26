import { expect, test } from "vitest";
import { parseBulk, summarize } from "./bulk";

test("all separators", () => {
  expect(parseBulk("apple - elma\nbook: kitap\nrun\tkoşmak\ngo; gitmek")).toEqual([
    { kind: "qa", front: "apple", back: "elma" },
    { kind: "qa", front: "book", back: "kitap" },
    { kind: "qa", front: "run", back: "koşmak" },
    { kind: "qa", front: "go", back: "gitmek" },
  ]);
});

test("line without separator becomes an exposure card", () => {
  expect(parseBulk("Mitokondri hücrenin enerji santralidir.")).toEqual([
    { kind: "exposure", front: "Mitokondri hücrenin enerji santralidir." },
  ]);
});

test("bulk_parse_edge_cases", () => {
  expect(parseBulk("\n  \n - \n: elma\nsite: http://x.com")).toEqual([
    { kind: "exposure", front: ": elma" },
    { kind: "qa", front: "site", back: "http://x.com" },
  ]);
  expect(parseBulk("well-known - iyi bilinen")[0]).toEqual({ kind: "qa", front: "well-known", back: "iyi bilinen" });
  expect(parseBulk("x".repeat(600))[0].front.length).toBe(500);
  expect(parseBulk("en dash – uzun tire")[0]).toEqual({ kind: "qa", front: "en dash", back: "uzun tire" });
  expect(parseBulk("windows\r\nline - satır\r\n")).toEqual([
    { kind: "exposure", front: "windows" },
    { kind: "qa", front: "line", back: "satır" },
  ]);
});

test("summary counts", () => {
  expect(summarize(parseBulk("a - b\nc\nd: e"))).toEqual({ qa: 2, exposure: 1 });
});

test("colon inside a URL or a clock time is not a separator", () => {
  expect(parseBulk("Kaynak https://x.com")).toEqual([{ kind: "exposure", front: "Kaynak https://x.com" }]);
  expect(parseBulk("Toplantı 14:30'da")).toEqual([{ kind: "exposure", front: "Toplantı 14:30'da" }]);
  expect(parseBulk("site: http://x.com")[0]).toEqual({ kind: "qa", front: "site", back: "http://x.com" });
  expect(parseBulk("saat: 14:30")[0]).toEqual({ kind: "qa", front: "saat", back: "14:30" });
});
