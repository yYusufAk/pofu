import { expect, test } from "vitest";
import { elapsedSecs, focusClock } from "./focusTime";
import type { FocusSession } from "./types";

const base: FocusSession = { id: "f", taskId: null, title: "x", phase: "work", startedAt: 1000, plannedSecs: 1500, pausedAt: null, pausedSecs: 0 };

test("counts down and then up", () => {
  expect(focusClock(base, 1000)).toEqual({ text: "25:00", progress: 0, over: false });
  expect(focusClock(base, 1000.4).text).toBe("25:00");
  expect(focusClock(base, 1601).text).toBe("14:59");
  expect(focusClock(base, 2500)).toEqual({ text: "+00:00", progress: 1, over: true });
  expect(focusClock(base, 2580).text).toBe("+01:20");
});

test("pauses freeze the clock", () => {
  const paused = { ...base, pausedAt: 1600 };
  expect(focusClock(paused, 9999).text).toBe("15:00");
  expect(elapsedSecs({ ...base, pausedSecs: 400 }, 2000)).toBe(600);
});

test("free mode shows elapsed time", () => {
  const free = { ...base, plannedSecs: 0 };
  expect(focusClock(free, 1065).text).toBe("01:05");
  expect(focusClock(free, 1000 + 3700).text).toBe("1:01:40");
  expect(focusClock(free, 1000 + 90 * 60).over).toBe(true);
});
