export function formatRemaining(dueAt: number, now: number): { overdue: boolean; text: string } {
  const diff = dueAt - now;
  if (diff < 0) return { overdue: true, text: "" };
  const min = Math.floor(diff / 60);
  if (min < 60) return { overdue: false, text: `${Math.max(min, 1)} dk` };
  const hours = Math.floor(min / 60);
  if (hours < 24) return { overdue: false, text: `${hours} sa` };
  return { overdue: false, text: `${Math.floor(hours / 24)} gün` };
}

export function greetingKey(d: Date): "morning" | "afternoon" | "evening" {
  const h = d.getHours();
  if (h >= 5 && h < 12) return "morning";
  if (h >= 12 && h < 18) return "afternoon";
  return "evening";
}

export function minToHHMM(min: number): string {
  const m = ((min % 1440) + 1440) % 1440;
  return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
}
