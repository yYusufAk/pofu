export type DueChip = "today" | "tomorrow" | "thisWeek" | "pick";

const DAY_MIN = 1440;

function awakeLen(wakeMin: number, sleepMin: number): number {
  const len = (((sleepMin - wakeMin) % DAY_MIN) + DAY_MIN) % DAY_MIN;
  return len === 0 ? DAY_MIN : len;
}

/** İçinde bulunulan uyanık günün takvim tarihi; uyku saatlerindeysek yaklaşan günün tarihi. */
export function awakeDayDate(now: Date, wakeMin: number, sleepMin: number): Date {
  const nowMin = now.getHours() * 60 + now.getMinutes();
  const sinceWake = (((nowMin - wakeMin) % DAY_MIN) + DAY_MIN) % DAY_MIN;
  const offsetDays = sinceWake < awakeLen(wakeMin, sleepMin) ? (nowMin < wakeMin ? -1 : 0) : nowMin < wakeMin ? 0 : 1;
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() + offsetDays);
}

/** Uyanık günün anahtarı: "2026-11-29" (Rust'taki gün anahtarıyla aynı biçim). */
export function awakeDayKey(now: Date, wakeMin: number, sleepMin: number): string {
  const d = awakeDayDate(now, wakeMin, sleepMin);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function endOf(day: Date, wakeMin: number, sleepMin: number): number {
  const end = new Date(day.getFullYear(), day.getMonth(), day.getDate(), 0, wakeMin + awakeLen(wakeMin, sleepMin));
  return end.getTime() / 1000;
}

/** Unix saniye. "Gün" uyanık gündür: görevin son anı o günün yatış saati (gece yarısından sonra olabilir). */
export function dueFromChip(chip: DueChip, now: Date, wakeMin: number, sleepMin: number, picked?: Date): number | null {
  let day: Date;
  if (chip === "pick") {
    if (!picked) return null;
    day = new Date(picked.getFullYear(), picked.getMonth(), picked.getDate());
  } else {
    day = awakeDayDate(now, wakeMin, sleepMin);
    if (chip === "tomorrow") day.setDate(day.getDate() + 1);
    if (chip === "thisWeek") day.setDate(day.getDate() + ((7 - day.getDay()) % 7));
  }
  return endOf(day, wakeMin, sleepMin);
}

/** İçinde bulunulan uyanık günün bitişi (unix saniye). */
export function awakeDayEnd(now: Date, wakeMin: number, sleepMin: number): number {
  return endOf(awakeDayDate(now, wakeMin, sleepMin), wakeMin, sleepMin);
}
