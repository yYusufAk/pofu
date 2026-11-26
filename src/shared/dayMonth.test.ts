import { expect, test } from "vitest";
import { parseDayMonth } from "./dayMonth";

const now = new Date(2026, 10, 27, 14, 0); // 27 Kasım 2026

test("day and month this year", () => {
  expect(parseDayMonth("30", "11", "", now)).toEqual({ ok: true, date: new Date(2026, 10, 30) });
});

test("today is allowed", () => {
  expect(parseDayMonth("27", "11", "", now)).toEqual({ ok: true, date: new Date(2026, 10, 27) });
});

test("a past day without a year rolls to next year", () => {
  expect(parseDayMonth("3", "2", "", now)).toEqual({ ok: true, date: new Date(2027, 1, 3) });
});

test("explicit year is kept", () => {
  expect(parseDayMonth("5", "1", "2028", now)).toEqual({ ok: true, date: new Date(2028, 0, 5) });
});

test("two-digit year means 20xx", () => {
  expect(parseDayMonth("5", "1", "28", now)).toEqual({ ok: true, date: new Date(2028, 0, 5) });
});

test("impossible dates are rejected", () => {
  expect(parseDayMonth("31", "4", "", now)).toEqual({ ok: false, error: "invalid" });
  expect(parseDayMonth("29", "2", "2027", now)).toEqual({ ok: false, error: "invalid" });
  expect(parseDayMonth("0", "5", "", now)).toEqual({ ok: false, error: "invalid" });
  expect(parseDayMonth("12", "13", "", now)).toEqual({ ok: false, error: "invalid" });
});

test("explicit past date is rejected", () => {
  expect(parseDayMonth("1", "1", "2026", now)).toEqual({ ok: false, error: "past" });
});

test("leap day finds the next leap year when no year is given", () => {
  expect(parseDayMonth("29", "2", "", now)).toEqual({ ok: true, date: new Date(2028, 1, 29) });
});

test("empty or non-numeric input is incomplete", () => {
  expect(parseDayMonth("", "11", "", now)).toEqual({ ok: false, error: "incomplete" });
  expect(parseDayMonth("a", "11", "", now)).toEqual({ ok: false, error: "incomplete" });
});
