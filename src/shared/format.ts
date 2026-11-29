export function formatRemaining(dueAt: number, now: number): { overdue: boolean; text: string } {
  const diff = dueAt - now;
  if (diff < 0) return { overdue: true, text: "" };
  const min = Math.floor(diff / 60);
  if (min < 60) return { overdue: false, text: `${Math.max(min, 1)} dk` };
  const hours = Math.floor(min / 60);
  if (hours < 24) return { overdue: false, text: `${hours} sa` };
  return { overdue: false, text: `${Math.floor(hours / 24)} gün` };
}

const MONTHS = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

/** Geçmiş an: "Bugün 09:12", "Dün 21:30", "27 Kasım 09:12" (başka yılsa yılıyla). */
export function formatPast(unix: number, now: Date): string {
  const d = new Date(unix * 1000);
  const time = minToHHMM(d.getHours() * 60 + d.getMinutes());
  const startOf = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((startOf(now) - startOf(d)) / 86_400_000);
  if (days === 0) return `Bugün ${time}`;
  if (days === 1) return `Dün ${time}`;
  const year = d.getFullYear() === now.getFullYear() ? "" : ` ${d.getFullYear()}`;
  return `${d.getDate()} ${MONTHS[d.getMonth()]}${year} ${time}`;
}

/** "45 dk", "1 sa", "2 sa 15 dk" */
export function formatMinutes(min: number): string {
  const h = Math.floor(min / 60);
  const m = min % 60;
  if (h === 0) return `${m} dk`;
  return m === 0 ? `${h} sa` : `${h} sa ${m} dk`;
}

export function formatSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1).replace(".", ",")} MB`;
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
