import { expect, test } from "vitest";
import { chime } from "./sound";

function fakeCtx() {
  const made: number[] = [];
  const param = { setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {} };
  const ctx = {
    currentTime: 0,
    state: "running",
    destination: {},
    resume: () => Promise.resolve(),
    createGain: () => ({ gain: { ...param }, connect: () => undefined }),
    createOscillator: () => {
      made.push(1);
      return { type: "sine", frequency: { ...param }, connect: () => undefined, start() {}, stop() {} };
    },
  };
  return { ctx, made };
}

test("chime_without_audio_is_noop", () => {
  expect(() => chime("task", null)).not.toThrow();
});

test("oscillators_scheduled_per_kind", () => {
  const counts = (["task", "reminder", "review", "done"] as const).map((k) => {
    const { ctx, made } = fakeCtx();
    chime(k, ctx as unknown as AudioContext);
    return made.length;
  });
  expect(counts).toEqual([2, 3, 2, 3]);
});

test("a throwing audio context never breaks the caller", () => {
  const bad = { createGain: () => { throw new Error("no audio"); } } as unknown as AudioContext;
  expect(() => chime("done", bad)).not.toThrow();
});
