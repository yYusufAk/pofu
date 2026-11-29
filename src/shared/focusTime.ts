import type { FocusSession } from "./types";

/** Serbest odakta bu kadar sonra "mola ister misin?" diye sorulur (Rust tarafındaki FLOW_CHECK_SECS ile aynı). */
export const FLOW_CHECK_SECS = 90 * 60;

/** Duraklamalar hariç geçen saniye. */
export function elapsedSecs(s: FocusSession, nowSec: number): number {
  return Math.max(0, (s.pausedAt ?? nowSec) - s.startedAt - s.pausedSecs);
}

export function targetSecs(s: FocusSession): number {
  return s.plannedSecs > 0 ? s.plannedSecs : FLOW_CHECK_SECS;
}

const mmss = (secs: number) => {
  const t = Math.floor(secs);
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const s = t % 60;
  const p = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${p(m)}:${p(s)}` : `${p(m)}:${p(s)}`;
};

export interface FocusClock {
  /** Gösterilecek süre: geri sayım; serbestte geçen süre; dolduysa "+01:20". */
  text: string;
  /** 0–1 */
  progress: number;
  over: boolean;
}

export function focusClock(s: FocusSession, nowSec: number): FocusClock {
  const e = elapsedSecs(s, nowSec);
  const target = targetSecs(s);
  const progress = Math.min(1, e / target);
  if (s.plannedSecs === 0) return { text: mmss(e), progress, over: e >= target };
  if (e >= target) return { text: `+${mmss(e - target)}`, progress: 1, over: true };
  // Yukarı yuvarla: 25:00 tam bir saniye görünsün, 00:00 olunca dolsun.
  return { text: mmss(Math.ceil(target - e)), progress, over: false };
}
