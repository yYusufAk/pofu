import { expect, test } from "vitest";
import { recall, sortCards } from "./recall";

const DAY = 86_400;
const NOW = 1_000 * DAY;
const card = (id: string, stability: number | null, daysAgo: number, createdAt = 0) => ({
  id,
  state: stability === null ? ("new" as const) : ("review" as const),
  stability,
  lastReviewAt: stability === null ? null : NOW - daysAgo * DAY,
  createdAt,
});

test("recall follows the FSRS curve: 90% exactly when the stability has passed", () => {
  expect(recall(card("a", 10, 10), NOW)).toBeCloseTo(0.9, 6);
  expect(recall(card("a", 10, 0), NOW)).toBe(1);
  expect(recall(card("a", 2, 6), NOW)).toBeCloseTo((1 + (19 / 81) * 3) ** -0.5, 9);
  expect(recall(card("a", null, 0), NOW)).toBeNull();
});

test("list shows the most at-risk card first and new ones last", () => {
  const v = [card("yeni", null, 0, 5), card("sağlam", 100, 110, 1), card("unutulmuş", 10, 60, 2), card("zayıf", 2, 6, 3)];
  expect(sortCards(v, "recall", NOW).map((c) => c.id)).toEqual(["unutulmuş", "zayıf", "sağlam", "yeni"]);
  expect(sortCards(v, "newest", NOW).map((c) => c.id)).toEqual(["yeni", "zayıf", "unutulmuş", "sağlam"]);
});
