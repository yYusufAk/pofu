import { expect, test } from "vitest";
import { answer, createSession, current, progress } from "./session";

const ids = (n: number) => Array.from({ length: n }, (_, i) => ({ id: `c${i}` }));

test("walks the queue in order", () => {
  let s = createSession(ids(3));
  expect(current(s)?.id).toBe("c0");
  s = answer(s, "good");
  expect(current(s)?.id).toBe("c1");
  expect(progress(s)).toEqual({ done: 1, total: 3 });
});

test("forgotten cards are not repeated in the same session (the server brings them back in 10 min)", () => {
  let s = createSession(ids(2));
  s = answer(s, "again");
  expect(s.queue.map((c) => c.id)).toEqual(["c1"]);
  expect(progress(s)).toEqual({ done: 1, total: 2 });
});

test("finishes when every card is answered", () => {
  let s = createSession(ids(2));
  s = answer(s, "hard");
  s = answer(s, "easy");
  expect(current(s)).toBeUndefined();
  expect(progress(s)).toEqual({ done: 2, total: 2 });
});
