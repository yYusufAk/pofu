export type DayMonthResult = { ok: true; date: Date } | { ok: false; error: "incomplete" | "invalid" | "past" };

const num = (s: string) => (/^\d+$/.test(s.trim()) ? Number(s.trim()) : NaN);

function build(y: number, m: number, d: number): Date | null {
  const date = new Date(y, m - 1, d);
  return date.getFullYear() === y && date.getMonth() === m - 1 && date.getDate() === d ? date : null;
}

/**
 * Sayı olarak girilen gün/ay(/yıl) → yerel gece yarısı tarihi.
 * Yıl boşsa bugünden itibaren ilk uygun yıl seçilir (geçmiş gün → gelecek yıl, 29 Şubat → sonraki artık yıl).
 * Yıl "28" gibi iki haneliyse 2028 sayılır.
 */
export function parseDayMonth(day: string, month: string, year: string, now: Date): DayMonthResult {
  const d = num(day);
  const m = num(month);
  if (Number.isNaN(d) || Number.isNaN(m)) return { ok: false, error: "incomplete" };
  if (d < 1 || d > 31 || m < 1 || m > 12) return { ok: false, error: "invalid" };
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());

  if (year.trim()) {
    let y = num(year);
    if (Number.isNaN(y)) return { ok: false, error: "incomplete" };
    if (y < 100) y += 2000;
    const date = build(y, m, d);
    if (!date) return { ok: false, error: "invalid" };
    return date < today ? { ok: false, error: "past" } : { ok: true, date };
  }

  for (let y = today.getFullYear(); y <= today.getFullYear() + 8; y++) {
    const date = build(y, m, d);
    if (date && date >= today) return { ok: true, date };
  }
  return { ok: false, error: "invalid" };
}
