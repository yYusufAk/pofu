import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { progressSummary } from "../../shared/api";
import { formatMinutes, minToHHMM } from "../../shared/format";
import Pofu from "../../shared/Pofu";
import type { ProgressSummary } from "../../shared/types";
import { useApp } from "../store";

const MIN_HOUR_SAMPLES = 10;
const pad = (h: number) => `${String(h).padStart(2, "0")}:00`;

function Stat({ value, label }: { value: string; label: string }) {
  return (
    <div className="rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]">
      <p className="font-display text-[34px] font-extrabold leading-none tabular-nums">{value}</p>
      <p className="mt-2 text-sm text-muted">{label}</p>
    </div>
  );
}

function HourStrip({ hours }: { hours: number[] }) {
  const { t } = useTranslation();
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(...hours, 1);
  const total = hours.reduce((a, b) => a + b, 0);
  if (total < MIN_HOUR_SAMPLES) return <p className="text-sm text-muted">{t("progress.hoursEmpty")}</p>;
  const top = [...hours.keys()].filter((h) => hours[h] > 0).sort((a, b) => hours[b] - hours[a]).slice(0, 2).sort((a, b) => a - b);

  return (
    <div>
      <div className="relative" onMouseLeave={() => setHover(null)}>
        <div className="flex h-14 gap-[2px]" aria-hidden="true">
          {hours.map((n, h) => (
            <div
              key={h}
              onMouseEnter={() => setHover(h)}
              className="flex-1 cursor-default rounded-[4px] transition-transform hover:scale-y-110"
              // Tek renk tonu: az = soluk, çok = koyu (büyüklük).
              style={{ background: n === 0 ? "var(--color-soft)" : `color-mix(in srgb, var(--color-primary) ${20 + Math.round((n / max) * 80)}%, var(--color-soft))` }}
            />
          ))}
        </div>
        {hover !== null && (
          <div
            className="pointer-events-none absolute -top-9 -translate-x-1/2 rounded-lg bg-ink px-2 py-1 text-xs whitespace-nowrap text-bg tabular-nums shadow"
            style={{ left: `${((hover + 0.5) / 24) * 100}%` }}
          >
            {pad(hover)}–{pad((hover + 1) % 24)}: {hours[hover]}
          </div>
        )}
      </div>
      <div className="mt-1.5 flex justify-between text-xs text-muted tabular-nums" aria-hidden="true">
        <span>00</span>
        <span>06</span>
        <span>12</span>
        <span>18</span>
        <span>23</span>
      </div>
      <p className="mt-3 text-sm">
        {top.length > 1 ? t("progress.peakHours", { a: pad(top[0]), b: pad(top[1]) }) : t("progress.peakHour", { a: pad(top[0]) })}
      </p>
      <table className="sr-only">
        <caption>{t("progress.hoursTitle")}</caption>
        <tbody>
          {hours.map((n, h) => (
            <tr key={h}>
              <th scope="row">{pad(h)}</th>
              <td>{n}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default function Progress() {
  const { t } = useTranslation();
  const mascot = useApp((s) => s.settings?.mascotEnabled ?? true);
  const [p, setP] = useState<ProgressSummary | null>(null);
  const daymap = useApp((s) => s.daymap);
  const shift = useApp((s) => s.profile?.learnedShiftMin ?? 0);
  const peak = daymap?.spans.find((s) => s.window === "peak");
  const days = t("weekdaysShort", { returnObjects: true }) as string[];

  useEffect(() => {
    void progressSummary().then(setP).catch(() => setP(null));
  }, []);

  if (!p) return null;
  const any = p.weekTasksDone + p.weekReviews + p.weekRemindersDone + p.weekFocusMin > 0;
  const great = p.activeDaysWeek >= 5;

  return (
    <div className="mx-auto max-w-[720px] px-8 pb-16 pt-8">
      <header>
        <h1 className="text-[30px] font-extrabold leading-tight">{t("progress.title")}</h1>
        <p className="mt-1 text-muted">{t("progress.subtitle")}</p>
      </header>

      <section className="mt-8 flex items-center gap-5 rounded-[var(--radius-card)] bg-primary px-6 py-5 text-on-primary shadow-[var(--shadow-lift)]">
        {mascot && (
          <span className="grid h-24 w-24 shrink-0 place-items-center rounded-full bg-card">
            <Pofu mood={great ? "cheer" : any ? "happy" : "idle"} size={76} />
          </span>
        )}
        <div>
          <p className="font-display text-[26px] font-extrabold leading-tight">
            {any ? t("progress.headline", { tasks: p.weekTasksDone, cards: p.weekReviews }) : t("progress.fresh")}
          </p>
          {p.weekRemindersDone > 0 && <p className="mt-1 text-sm opacity-85">{t("progress.reminders", { count: p.weekRemindersDone })}</p>}
          {p.weekFocusMin > 0 && <p className="mt-1 text-sm opacity-85">{t("progress.focus", { time: formatMinutes(p.weekFocusMin) })}</p>}
        </div>
      </section>

      <section className="mt-6 rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]">
        <div className="flex items-center justify-between">
          <p className="text-[15px]">{t("progress.activeDays", { count: p.activeDaysWeek })}</p>
          {great && <p className="font-semibold text-success">{t("progress.greatWeek")}</p>}
        </div>
        <ol className="mt-4 flex justify-between" aria-label={t("progress.activeDays", { count: p.activeDaysWeek })}>
          {days.map((d, i) => (
            <li key={d} className="flex flex-col items-center gap-1.5">
              <span className={`h-9 w-9 rounded-full ${(p.activeDaysMask & (1 << i)) !== 0 ? "bg-sun" : "bg-soft"}`} aria-hidden="true" />
              <span className="text-xs text-muted">{d}</span>
              <span className="sr-only">{(p.activeDaysMask & (1 << i)) !== 0 ? t("progress.dayActive") : t("progress.dayEmpty")}</span>
            </li>
          ))}
        </ol>
      </section>

      <section className="mt-6 rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]">
        <div className="flex items-baseline justify-between gap-4">
          <h2 className="text-[17px] font-bold">{t("progress.workTitle")}</h2>
          {p.todayWorkMin > 0 && <p className="text-sm font-semibold text-primary-strong">{t("progress.workToday", { time: formatMinutes(p.todayWorkMin) })}</p>}
        </div>
        {p.weekWorkDays.every((m) => m === 0) ? (
          <p className="mt-2 text-sm text-muted">{t("progress.workNone")}</p>
        ) : (
          <>
            <ol className="mt-4 flex h-32 items-end justify-between gap-2" aria-label={t("progress.workTitle")}>
              {days.map((d, i) => {
                const m = p.weekWorkDays[i];
                const max = Math.max(...p.weekWorkDays, 1);
                return (
                  <li key={d} className="flex h-full flex-1 flex-col items-center justify-end gap-1.5">
                    <span className="text-xs text-muted tabular-nums">{m > 0 ? formatMinutes(m) : ""}</span>
                    <span className="w-full max-w-9 rounded-lg bg-primary/80" style={{ height: `${Math.max(m > 0 ? 6 : 2, (m / max) * 80)}%`, opacity: m > 0 ? 1 : 0.25 }} />
                    <span className="text-xs text-muted">{d}</span>
                  </li>
                );
              })}
            </ol>
            {p.topTasks.length > 0 && (
              <>
                <h3 className="mb-1 mt-5 text-sm font-semibold text-muted">{t("progress.topTasks")}</h3>
                <ul className="space-y-1">
                  {p.topTasks.map((x) => (
                    <li key={x.title} className="flex justify-between gap-4 text-[15px]">
                      <span className="min-w-0 truncate">{x.title}</span>
                      <span className="shrink-0 text-muted tabular-nums">{formatMinutes(x.minutes)}</span>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </>
        )}
      </section>

      <section className="mt-6 rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]">
        <h2 className="text-[17px] font-bold">{t("progress.workHoursTitle")}</h2>
        <p className="mb-12 mt-1 text-sm text-muted">{t("progress.workHoursHint")}</p>
        <HourStrip hours={p.workHours} />
      </section>

      <section className="mt-6 rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]">
        <h2 className="text-[17px] font-bold">{t("progress.hoursTitle")}</h2>
        <p className="mb-12 mt-1 text-sm text-muted">{t("progress.hoursHint")}</p>
        <HourStrip hours={p.hours} />
        {shift !== 0 && peak && daymap && (
          <p className="mt-2 text-sm text-muted">
            {t(shift > 0 ? "progress.learnedLater" : "progress.learnedEarlier", {
              from: minToHHMM(daymap.wakeMin + peak.start),
              to: minToHHMM(daymap.wakeMin + peak.end),
              time: formatMinutes(Math.abs(shift)),
            })}
          </p>
        )}
      </section>

      <h2 className="mt-8 text-[17px] font-bold">{t("progress.memoryTitle")}</h2>
      {p.retention30d === null ? (
        <p className="mt-2 text-sm text-muted">{t("progress.noReviews")}</p>
      ) : (
        <div className="mt-3 grid grid-cols-3 gap-3">
          <Stat value={`%${Math.round(p.retention30d * 100)}`} label={t("progress.retention")} />
          <Stat value={String(p.reviews30d)} label={t("progress.reviews", { count: p.reviews30d }).replace(/^\d+\s/, "")} />
          <Stat value={String(p.cardsTotal)} label={t("progress.cards", { count: p.cardsTotal }).replace(/^\d+\s/, "")} />
        </div>
      )}
    </div>
  );
}
