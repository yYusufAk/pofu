export type DueChip = "today" | "tomorrow" | "thisWeek" | "pick";

/** Unix saniye. Görevin son anı, o günün yatış saatidir; yatış 12:00'den önceyse ertesi takvim günüdür. */
export function dueFromChip(chip: DueChip, now: Date, sleepMin: number, picked?: Date): number | null {
  let day: Date;
  if (chip === "pick") {
    if (!picked) return null;
    day = new Date(picked.getFullYear(), picked.getMonth(), picked.getDate());
  } else {
    day = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    if (chip === "tomorrow") day.setDate(day.getDate() + 1);
    if (chip === "thisWeek") day.setDate(day.getDate() + ((7 - day.getDay()) % 7));
  }
  const rollsOver = sleepMin < 12 * 60;
  const end = new Date(day.getFullYear(), day.getMonth(), day.getDate() + (rollsOver ? 1 : 0), Math.floor(sleepMin / 60), sleepMin % 60);
  return end.getTime() / 1000;
}
