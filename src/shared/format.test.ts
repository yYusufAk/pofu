import { expect, test } from "vitest";
import { formatRemaining, greetingKey } from "./format";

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
