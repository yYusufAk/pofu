import type { BusyRange } from "./types";

export const DAY_MIN = 1440;

/** Sıralar; aynı günde çakışan ve bitişik aralıkları birleştirir. */
export function mergeRanges(ranges: BusyRange[]): BusyRange[] {
  const out: BusyRange[] = [];
  for (const r of [...ranges].sort((a, b) => a.day - b.day || a.from - b.from)) {
    const last = out[out.length - 1];
    if (last && last.day === r.day && r.from <= last.to) last.to = Math.max(last.to, r.to);
    else out.push({ ...r });
  }
  return out;
}

/** `days` günlerinde [from, to) aralığını işaretler (`on`) ya da siler. */
export function paint(ranges: BusyRange[], days: number[], from: number, to: number, on: boolean): BusyRange[] {
  if (from >= to) return mergeRanges(ranges);
  if (on) return mergeRanges([...ranges, ...days.map((day) => ({ day, from, to }))]);
  return mergeRanges(
    ranges.flatMap((r) => {
      if (!days.includes(r.day)) return [r];
      const left = { ...r, to: Math.min(r.to, from) };
      const right = { ...r, from: Math.max(r.from, to) };
      return [left, right].filter((x) => x.from < x.to);
    }),
  );
}

/** Saatle ekleme: bitiş başlangıçtan önceyse ertesi güne taşar; eşitse bütün gün. */
export function addByTime(ranges: BusyRange[], days: number[], from: number, to: number): BusyRange[] {
  if (from === to) return paint(ranges, days, 0, DAY_MIN, true);
  if (from < to) return paint(ranges, days, from, to, true);
  const evening = paint(ranges, days, from, DAY_MIN, true);
  return paint(evening, days.map((d) => (d + 1) % 7), 0, to, true);
}

export const isBusy = (ranges: BusyRange[], day: number, minute: number) => ranges.some((r) => r.day === day && r.from <= minute && minute < r.to);

export interface BusyGroup {
  days: number[];
  from: number;
  to: number;
}

/** Listede göstermek için: aynı saatler tek satırda, günleriyle. */
export function groupRanges(ranges: BusyRange[]): BusyGroup[] {
  const groups: BusyGroup[] = [];
  for (const r of mergeRanges(ranges)) {
    const g = groups.find((x) => x.from === r.from && x.to === r.to);
    if (g) g.days.push(r.day);
    else groups.push({ days: [r.day], from: r.from, to: r.to });
  }
  return groups.sort((a, b) => a.days[0] - b.days[0] || a.from - b.from);
}

/** 1440 → "24:00" (gün sonu). */
export function clock(min: number): string {
  return `${String(Math.floor(min / 60)).padStart(2, "0")}:${String(min % 60).padStart(2, "0")}`;
}
