import { expect, test } from "vitest";
import { dueFromChip } from "./due";

const now = new Date(2026, 10, 26, 10, 0); // Perşembe
const secs = (d: Date) => d.getTime() / 1000;

test("today ends at bedtime", () => {
  expect(dueFromChip("today", now, 23 * 60)).toBe(secs(new Date(2026, 10, 26, 23, 0)));
});
test("bedtime after midnight rolls to next calendar day", () => {
  expect(dueFromChip("today", now, 90)).toBe(secs(new Date(2026, 10, 27, 1, 30)));
});
test("tomorrow", () => {
  expect(dueFromChip("tomorrow", now, 23 * 60)).toBe(secs(new Date(2026, 10, 27, 23, 0)));
});
test("this week ends Sunday", () => {
  expect(dueFromChip("thisWeek", now, 23 * 60)).toBe(secs(new Date(2026, 10, 29, 23, 0)));
});
test("this week on Sunday is the same day", () => {
  expect(dueFromChip("thisWeek", new Date(2026, 10, 29, 9, 0), 23 * 60)).toBe(secs(new Date(2026, 10, 29, 23, 0)));
});
test("picked date uses bedtime of that day", () => {
  expect(dueFromChip("pick", now, 23 * 60, new Date(2026, 11, 3))).toBe(secs(new Date(2026, 11, 3, 23, 0)));
});
test("pick without date is null", () => {
  expect(dueFromChip("pick", now, 23 * 60)).toBeNull();
});
