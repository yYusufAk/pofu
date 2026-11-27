import { minToHHMM } from "./format";
import type { Rule } from "./types";

export const WEEKDAYS = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
const WEEKDAY_POSSESSIVE = ["Pazartesisi", "Salısı", "Çarşambası", "Perşembesi", "Cuması", "Cumartesisi", "Pazarı"];
export const MONTHS = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

export const ALL_DAYS = 0x7f;
export const WEEKDAYS_MASK = 0x1f;
export const WEEKEND_MASK = 0x60;

// Sayının okunuşundaki son sese göre bulunma eki: "1'inde", "6'sında", "9'unda", "10'unda".
const ONES = ["", "inde", "sinde", "ünde", "ünde", "inde", "sında", "sinde", "inde", "unda"];
const TENS = ["", "unda", "sinde", "unda"];

export function monthDaySuffix(day: number): string {
  const suffix = day % 10 === 0 ? TENS[day / 10] : ONES[day % 10];
  return `${day}'${suffix}`;
}

export function describeDays(mask: number): string {
  if (mask === ALL_DAYS) return "Her gün";
  if (mask === WEEKDAYS_MASK) return "Hafta içi";
  if (mask === WEEKEND_MASK) return "Hafta sonu";
  return WEEKDAYS.filter((_, i) => mask & (1 << i)).join(", ");
}

export function describeEvery(min: number): string {
  if (min % 1440 === 0) return min === 1440 ? "günde bir" : `${min / 1440} günde bir`;
  if (min % 60 === 0) return min === 60 ? "saatte bir" : `${min / 60} saatte bir`;
  if (min > 60) return `${Math.floor(min / 60)} saat ${min % 60} dakikada bir`;
  return `${min} dakikada bir`;
}

function joinTimes(times: number[]): string {
  const t = [...times].sort((a, b) => a - b).map(minToHHMM);
  return t.length <= 1 ? t.join("") : `${t.slice(0, -1).join(", ")} ve ${t[t.length - 1]}`;
}

export function describeRule(r: Rule, now = new Date()): string {
  switch (r.type) {
    case "interval": {
      const window = r.fromMin === r.toMin ? "," : ` ${minToHHMM(r.fromMin)}–${minToHHMM(r.toMin)} arası,`;
      return `${describeDays(r.days)}${window} ${describeEvery(r.everyMin)}`;
    }
    case "weekly":
      return `${describeDays(r.days)} ${joinTimes(r.times)}`;
    case "monthlyDay":
      return `Her ayın ${monthDaySuffix(r.day)} ${minToHHMM(r.time)}`;
    case "monthlyLast":
      return `Her ayın son günü ${minToHHMM(r.time)}`;
    case "monthlyNthWeekday": {
      const which = r.nth === 5 ? "son" : `${r.nth}.`;
      return `Her ayın ${which} ${WEEKDAY_POSSESSIVE[r.weekday]} ${minToHHMM(r.time)}`;
    }
    case "yearly":
      return `Her yıl ${r.day} ${MONTHS[r.month - 1]} ${minToHHMM(r.time)}`;
    case "goal":
      return `Haftada ${r.perWeek} kez`;
    case "once": {
      const year = r.year === now.getFullYear() ? "" : ` ${r.year}`;
      return `Bir kez: ${r.day} ${MONTHS[r.month - 1]}${year} ${minToHHMM(r.time)}`;
    }
  }
}

/** "Bugün 22:00", "Yarın 09:00", bu hafta içindeyse gün adı, değilse "8 Aralık 10:00". */
export function formatNext(unix: number, now: Date): string {
  const d = new Date(unix * 1000);
  const time = minToHHMM(d.getHours() * 60 + d.getMinutes());
  const startOf = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((startOf(d) - startOf(now)) / 86_400_000);
  if (days === 0) return `Bugün ${time}`;
  if (days === 1) return `Yarın ${time}`;
  if (days > 1 && days < 7) return `${WEEKDAYS[(d.getDay() + 6) % 7]} ${time}`;
  return `${d.getDate()} ${MONTHS[d.getMonth()]} ${time}`;
}
