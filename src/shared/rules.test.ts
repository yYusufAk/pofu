import { expect, test } from "vitest";
import { describeRule, formatNext, monthDaySuffix } from "./rules";

test("interval every day", () => {
  expect(describeRule({ type: "interval", everyMin: 20, fromMin: 540, toMin: 1320, days: 0x7f })).toBe("Her gün 09:00–22:00 arası, 20 dakikada bir");
});
test("interval weekdays with hours and minutes", () => {
  expect(describeRule({ type: "interval", everyMin: 90, fromMin: 540, toMin: 1080, days: 0x1f })).toBe("Hafta içi 09:00–18:00 arası, 1 saat 30 dakikada bir");
});
test("interval round hours and whole day", () => {
  expect(describeRule({ type: "interval", everyMin: 60, fromMin: 0, toMin: 0, days: 0x60 })).toBe("Hafta sonu, saatte bir");
  expect(describeRule({ type: "interval", everyMin: 120, fromMin: 600, toMin: 1200, days: 0x7f })).toBe("Her gün 10:00–20:00 arası, 2 saatte bir");
});
test("daily at one time", () => {
  expect(describeRule({ type: "weekly", days: 0x7f, times: [1320] })).toBe("Her gün 22:00");
});
test("selected days, several times sorted", () => {
  expect(describeRule({ type: "weekly", days: 0b0010101, times: [1200, 480] })).toBe("Pazartesi, Çarşamba, Cuma 08:00 ve 20:00");
  expect(describeRule({ type: "weekly", days: 0x7f, times: [780, 480, 1200] })).toBe("Her gün 08:00, 13:00 ve 20:00");
});
test("monthly variants", () => {
  expect(describeRule({ type: "monthlyDay", day: 1, time: 540 })).toBe("Her ayın 1'inde 09:00");
  expect(describeRule({ type: "monthlyLast", time: 1200 })).toBe("Her ayın son günü 20:00");
  expect(describeRule({ type: "monthlyNthWeekday", nth: 2, weekday: 1, time: 600 })).toBe("Her ayın 2. Salısı 10:00");
  expect(describeRule({ type: "monthlyNthWeekday", nth: 5, weekday: 4, time: 600 })).toBe("Her ayın son Cuması 10:00");
});
test("once shows the year only when it is not this year", () => {
  const now = new Date(2026, 10, 27);
  expect(describeRule({ type: "once", year: 2026, month: 11, day: 27, time: 1260 }, now)).toBe("Bir kez: 27 Kasım 21:00");
  expect(describeRule({ type: "once", year: 2027, month: 1, day: 3, time: 540 }, now)).toBe("Bir kez: 3 Ocak 2027 09:00");
});
test("yearly and goal", () => {
  expect(describeRule({ type: "yearly", month: 2, day: 14, time: 600 })).toBe("Her yıl 14 Şubat 10:00");
  expect(describeRule({ type: "goal", perWeek: 3 })).toBe("Haftada 3 kez");
});
test("monthly suffixes follow vowel harmony", () => {
  expect([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 20, 30, 31].map(monthDaySuffix)).toEqual([
    "1'inde", "2'sinde", "3'ünde", "4'ünde", "5'inde", "6'sında", "7'sinde", "8'inde", "9'unda", "10'unda", "20'sinde", "30'unda", "31'inde",
  ]);
});

const now = new Date(2026, 10, 26, 10, 0); // Perşembe
const s = (d: Date) => d.getTime() / 1000;
test("formatNext is relative and readable", () => {
  expect(formatNext(s(new Date(2026, 10, 26, 22, 0)), now)).toBe("Bugün 22:00");
  expect(formatNext(s(new Date(2026, 10, 27, 9, 0)), now)).toBe("Yarın 09:00");
  expect(formatNext(s(new Date(2026, 10, 30, 8, 0)), now)).toBe("Pazartesi 08:00");
  expect(formatNext(s(new Date(2026, 11, 8, 10, 0)), now)).toBe("8 Aralık 10:00");
});
