import { expect, test } from "vitest";
import { addByTime, clock, groupRanges, isBusy, paint } from "./busy";

const r = (day: number, from: number, to: number) => ({ day, from, to });

test("marking merges, erasing splits", () => {
  let v = paint([], [0, 1], 540, 600, true);
  v = paint(v, [0], 600, 660, true);
  expect(v).toEqual([r(0, 540, 660), r(1, 540, 600)]);
  v = paint(v, [0], 570, 600, false);
  expect(v).toEqual([r(0, 540, 570), r(0, 600, 660), r(1, 540, 600)]);
  expect(paint(v, [0, 1], 0, 1440, false)).toEqual([]);
  expect(paint([r(0, 1, 2)], [0], 5, 5, true)).toEqual([r(0, 1, 2)]);
});

test("adding by time handles nights and whole days", () => {
  expect(addByTime([], [2], 580, 685)).toEqual([r(2, 580, 685)]);
  expect(addByTime([], [6], 1320, 120)).toEqual([r(0, 0, 120), r(6, 1320, 1440)]);
  expect(addByTime([], [3], 540, 540)).toEqual([r(3, 0, 1440)]);
});

test("groups share a row and days stay in order", () => {
  const v = [r(4, 540, 720), r(0, 540, 720), r(2, 600, 660)];
  expect(groupRanges(v)).toEqual([
    { days: [0, 4], from: 540, to: 720 },
    { days: [2], from: 600, to: 660 },
  ]);
  expect(isBusy(v, 0, 540)).toBe(true);
  expect(isBusy(v, 0, 720)).toBe(false);
  expect([clock(0), clock(585), clock(1440)]).toEqual(["00:00", "09:45", "24:00"]);
});
