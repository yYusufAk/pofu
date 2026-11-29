import { expect, test } from "vitest";
import { formatMinutes, formatPast, formatRemaining, formatSize, greetingKey } from "./format";

const NOW = 1_764_000_000;

test("minutes under an hour", () => {
  expect(formatRemaining(NOW + 45 * 60, NOW)).toEqual({ overdue: false, text: "45 dk" });
});
test("hours under a day", () => {
  expect(formatRemaining(NOW + 3 * 3600 + 600, NOW)).toEqual({ overdue: false, text: "3 sa" });
});
test("days", () => {
  expect(formatRemaining(NOW + 2 * 86400 + 100, NOW)).toEqual({ overdue: false, text: "2 gün" });
});
test("past due is overdue", () => {
  expect(formatRemaining(NOW - 10, NOW).overdue).toBe(true);
});
test("greeting by hour", () => {
  expect(greetingKey(new Date(2026, 10, 26, 8))).toBe("morning");
  expect(greetingKey(new Date(2026, 10, 26, 14))).toBe("afternoon");
  expect(greetingKey(new Date(2026, 10, 26, 20))).toBe("evening");
});

test("past moments read naturally", () => {
  const now = new Date(2026, 10, 29, 10, 0);
  const at = (...a: [number, number, number, number, number]) => new Date(...a).getTime() / 1000;
  expect(formatPast(at(2026, 10, 29, 9, 12), now)).toBe("Bugün 09:12");
  expect(formatPast(at(2026, 10, 28, 23, 59), now)).toBe("Dün 23:59");
  expect(formatPast(at(2026, 10, 27, 9, 5), now)).toBe("27 Kasım 09:05");
  expect(formatPast(at(2025, 11, 31, 9, 5), now)).toBe("31 Aralık 2025 09:05");
});

test("file sizes", () => {
  expect(formatSize(300)).toBe("1 KB");
  expect(formatSize(84_000)).toBe("82 KB");
  expect(formatSize(1_572_864)).toBe("1,5 MB");
});

test("minutes as hours", () => {
  expect([45, 60, 135].map(formatMinutes)).toEqual(["45 dk", "1 sa", "2 sa 15 dk"]);
});
