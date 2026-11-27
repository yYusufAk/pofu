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

test("again sends the card to the end", () => {
  let s = createSession(ids(3));
  s = answer(s, "again");
  expect(s.queue.map((c) => c.id)).toEqual(["c1", "c2", "c0"]);
  expect(progress(s)).toEqual({ done: 0, total: 3 });
});

test("again_card_requeued_at_most_twice", () => {
  let s = createSession(ids(1));
  s = answer(s, "again");
  s = answer(s, "again");
  expect(current(s)?.id).toBe("c0");
  s = answer(s, "again");
  expect(current(s)).toBeUndefined();
  expect(progress(s)).toEqual({ done: 1, total: 1 });
});

test("progress counts unique cards and finishes when the queue is empty", () => {
  let s = createSession(ids(2));
  s = answer(s, "again");
  s = answer(s, "good");
  s = answer(s, "hard");
  expect(current(s)).toBeUndefined();
  expect(progress(s)).toEqual({ done: 2, total: 2 });
});

test("again on an answerless card does not repeat it in the session", () => {
  let s = createSession([{ id: "e", kind: "exposure" }, { id: "q", kind: "qa" }]);
  s = answer(s, "again");
  expect(s.queue.map((c) => c.id)).toEqual(["q"]);
  expect(progress(s)).toEqual({ done: 1, total: 2 });
});
