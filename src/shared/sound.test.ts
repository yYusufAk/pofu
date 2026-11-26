import { expect, test, vi } from "vitest";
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

test("a suspended context that resumes right away still plays", async () => {
  const { ctx, made } = fakeCtx();
  ctx.state = "suspended";
  chime("task", ctx as unknown as AudioContext);
  expect(made.length).toBe(0);
  await Promise.resolve();
  await Promise.resolve();
  expect(made.length).toBe(2);
});

test("a context that resumes late skips the stale chime", async () => {
  vi.useFakeTimers();
  try {
    const { ctx, made } = fakeCtx();
    ctx.state = "suspended";
    let open = () => {};
    ctx.resume = () => new Promise<void>((r) => (open = r));
    chime("task", ctx as unknown as AudioContext);
    vi.advanceTimersByTime(5_000); // kullanıcı ancak sonra tıkladı
    open();
    await Promise.resolve();
    await Promise.resolve();
    expect(made.length).toBe(0);
  } finally {
    vi.useRealTimers();
  }
});

test("a rejected resume is swallowed", async () => {
  const { ctx } = fakeCtx();
  ctx.state = "suspended";
  ctx.resume = () => Promise.reject(new Error("blocked"));
  expect(() => chime("done", ctx as unknown as AudioContext)).not.toThrow();
  await Promise.resolve();
});
