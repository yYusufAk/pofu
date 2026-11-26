import { expect, test } from "vitest";
import { awakeDayDate, awakeDayEnd, dueFromChip } from "./due";

const now = new Date(2026, 10, 26, 10, 0); // Perşembe
const secs = (d: Date) => d.getTime() / 1000;
const W7 = 7 * 60;

test("today ends at bedtime", () => {
  expect(dueFromChip("today", now, W7, 23 * 60)).toBe(secs(new Date(2026, 10, 26, 23, 0)));
});
test("bedtime after midnight rolls to next calendar day", () => {
  expect(dueFromChip("today", now, 9 * 60, 90)).toBe(secs(new Date(2026, 10, 27, 1, 30)));
});
test("tomorrow", () => {
  expect(dueFromChip("tomorrow", now, W7, 23 * 60)).toBe(secs(new Date(2026, 10, 27, 23, 0)));
});
test("this week ends Sunday", () => {
  expect(dueFromChip("thisWeek", now, W7, 23 * 60)).toBe(secs(new Date(2026, 10, 29, 23, 0)));
});
test("this week on Sunday is the same day", () => {
  expect(dueFromChip("thisWeek", new Date(2026, 10, 29, 9, 0), W7, 23 * 60)).toBe(secs(new Date(2026, 10, 29, 23, 0)));
});
test("picked date uses bedtime of that day", () => {
  expect(dueFromChip("pick", now, W7, 23 * 60, new Date(2026, 11, 3))).toBe(secs(new Date(2026, 11, 3, 23, 0)));
});
test("pick without date is null", () => {
  expect(dueFromChip("pick", now, W7, 23 * 60)).toBeNull();
});

// Gece yarısından sonra yatan kullanıcı (09:00–01:30): 27'si 00:30'da hâlâ 26'sının uyanık günündedir.
const lateNight = new Date(2026, 10, 27, 0, 30);
test("after midnight, today still means the current awake day", () => {
  expect(dueFromChip("today", lateNight, 9 * 60, 90)).toBe(secs(new Date(2026, 10, 27, 1, 30)));
});
test("after midnight, tomorrow is the next awake day", () => {
  expect(dueFromChip("tomorrow", lateNight, 9 * 60, 90)).toBe(secs(new Date(2026, 10, 28, 1, 30)));
});
test("awakeDayEnd for late sleeper after midnight", () => {
  expect(awakeDayEnd(lateNight, 9 * 60, 90)).toBe(secs(new Date(2026, 10, 27, 1, 30)));
});
test("awakeDayEnd for normal day", () => {
  expect(awakeDayEnd(now, W7, 23 * 60)).toBe(secs(new Date(2026, 10, 26, 23, 0)));
});
test("normal sleeper in the small hours: today is the upcoming awake day", () => {
  expect(dueFromChip("today", new Date(2026, 10, 27, 2, 0), W7, 23 * 60)).toBe(secs(new Date(2026, 10, 27, 23, 0)));
});

test("after midnight but before bedtime, the awake day is still yesterday", () => {
  // kalkış 08:00, yatış 02:00; saat 01:00 → hâlâ 26 Kasım'ın uyanık günü
  expect(awakeDayDate(new Date(2026, 10, 27, 1, 0), 480, 120)).toEqual(new Date(2026, 10, 26));
  expect(awakeDayDate(new Date(2026, 10, 27, 9, 0), 480, 120)).toEqual(new Date(2026, 10, 27));
});
