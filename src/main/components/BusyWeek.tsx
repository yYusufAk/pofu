import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { DAY_MIN, addByTime, clock, groupRanges, isBusy, paint } from "../../shared/busy";
import { minToHHMM } from "../../shared/format";
import { WEEKDAYS } from "../../shared/rules";
import type { BusyRange } from "../../shared/types";

const SNAP = 30;
const field = "rounded-xl bg-soft px-3 py-2 text-[15px] tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-primary";
const toMin = (v: string) => {
  const [h, m] = v.split(":").map(Number);
  return h * 60 + m;
};

interface Drag {
  day: number;
  minute: number;
  endDay: number;
  endMinute: number;
  on: boolean;
}

/** Sürüklenen dikdörtgen: günler ve saat aralığı. */
function rect(d: Drag) {
  const [a, b] = [Math.min(d.day, d.endDay), Math.max(d.day, d.endDay)];
  return {
    days: Array.from({ length: b - a + 1 }, (_, i) => a + i),
    from: Math.min(d.minute, d.endMinute),
    to: Math.min(DAY_MIN, Math.max(d.minute, d.endMinute) + SNAP),
  };
}

/** Haftalık dolu saatler: tabloda sürükleyerek ya da gün ve saat yazarak işaretlenir. */
export default function BusyWeek({ ranges, onChange }: { ranges: BusyRange[]; onChange: (r: BusyRange[]) => void }) {
  const { t } = useTranslation();
  const short = t("reminders.builder.dayShort", { returnObjects: true }) as string[];
  const grid = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [days, setDays] = useState<number[]>([]);
  const [from, setFrom] = useState("09:00");
  const [to, setTo] = useState("12:00");

  // Gece saatleri yer kaplamasın; daha erken işaretli saat varsa oradan başlar.
  const start = Math.min(6 * 60, ...ranges.map((r) => Math.floor(r.from / 60) * 60));
  const span = DAY_MIN - start;
  const pct = (min: number) => `${((Math.max(min, start) - start) / span) * 100}%`;
  const hours = Array.from({ length: Math.floor(span / 180) + 1 }, (_, i) => start + i * 180).filter((m) => m < DAY_MIN);
  const shown = drag ? paint(ranges, rect(drag).days, rect(drag).from, rect(drag).to, drag.on) : ranges;

  function cell(e: React.PointerEvent): { day: number; minute: number } | null {
    const box = grid.current?.getBoundingClientRect();
    if (!box) return null;
    const x = Math.min(Math.max((e.clientX - box.left) / box.width, 0), 0.9999);
    const y = Math.min(Math.max((e.clientY - box.top) / box.height, 0), 0.9999);
    return { day: Math.floor(y * 7), minute: Math.floor((start + x * span) / SNAP) * SNAP };
  }

  const label = drag ? rect(drag) : null;
  const dayNames = (list: number[]) =>
    list.length === 7 ? t("reminders.builder.days.all") : list.join() === "0,1,2,3,4" ? t("reminders.builder.days.weekdays") : list.join() === "5,6" ? t("reminders.builder.days.weekend") : list.map((d) => short[d]).join(", ");

  return (
    <div>
      <p className="text-sm text-muted">{t("settings.busy.hint")}</p>
      <div className="mt-4 flex gap-2">
        <div className="flex flex-col gap-1 self-start text-xs text-muted" aria-hidden="true">
          {short.map((d) => (
            <span key={d} className="flex h-7 w-8 items-center">
              {d}
            </span>
          ))}
        </div>
        <div className="min-w-0 flex-1">
          <div
            ref={grid}
            role="img"
            aria-label={t("settings.busy.gridLabel")}
            className="relative grid cursor-crosshair touch-none select-none grid-rows-7 gap-1"
            onPointerDown={(e) => {
              const c = cell(e);
              if (!c || e.button !== 0) return;
              e.currentTarget.setPointerCapture(e.pointerId);
              // Dolu yerden başlayınca siler, boş yerden başlayınca işaretler.
              setDrag({ day: c.day, minute: c.minute, endDay: c.day, endMinute: c.minute, on: !isBusy(ranges, c.day, c.minute) });
            }}
            onPointerMove={(e) => {
              const c = drag && cell(e);
              if (c) setDrag({ ...drag, endDay: c.day, endMinute: c.minute });
            }}
            onPointerUp={() => {
              if (drag) onChange(shown);
              setDrag(null);
            }}
            onPointerCancel={() => setDrag(null)}
          >
            {short.map((d, day) => (
              <div key={d} className="relative h-7 overflow-hidden rounded-lg bg-soft">
                {shown
                  .filter((r) => r.day === day)
                  .map((r) => (
                    <span key={r.from} className="absolute inset-y-0 rounded-md bg-primary/80" style={{ left: pct(r.from), right: `${100 - parseFloat(pct(r.to))}%` }} />
                  ))}
                {hours.slice(1).map((m) => (
                  <span key={m} className="absolute inset-y-0 w-px bg-line/70" style={{ left: pct(m) }} />
                ))}
              </div>
            ))}
          </div>
          <div className="relative mt-1 h-4 text-xs text-muted tabular-nums" aria-hidden="true">
            {hours.map((m) => (
              <span key={m} className="absolute" style={{ left: pct(m) }}>
                {String(m / 60).padStart(2, "0")}
              </span>
            ))}
            <span className="absolute right-0">24</span>
          </div>
        </div>
      </div>
      <p className="mt-1 h-5 text-sm text-muted tabular-nums" aria-live="off">
        {label && drag ? `${drag.on ? t("settings.busy.marking") : t("settings.busy.erasing")}: ${dayNames(label.days)} ${clock(label.from)}–${clock(label.to)}` : ""}
      </p>

      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        {short.map((d, i) => {
          const on = days.includes(i);
          return (
            <button
              key={d}
              type="button"
              aria-pressed={on}
              aria-label={WEEKDAYS[i]}
              onClick={() => setDays((cur) => (cur.includes(i) ? cur.filter((x) => x !== i) : [...cur, i].sort((a, b) => a - b)))}
              className={`h-9 w-11 rounded-xl text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${on ? "bg-primary font-semibold text-on-primary" : "bg-soft text-muted hover:text-ink"}`}
            >
              {d}
            </button>
          );
        })}
        <span className="ml-1 flex items-center gap-2">
          <input type="time" value={from} onChange={(e) => e.target.value && setFrom(e.target.value)} aria-label={t("settings.busy.from")} className={field} />
          <span className="text-muted">–</span>
          <input type="time" value={to} onChange={(e) => e.target.value && setTo(e.target.value)} aria-label={t("settings.busy.to")} className={field} />
        </span>
        <button
          type="button"
          disabled={days.length === 0}
          onClick={() => {
            onChange(addByTime(ranges, days, toMin(from), toMin(to)));
            setDays([]);
          }}
          className="rounded-full bg-primary px-5 py-2 text-sm font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
        >
          {t("settings.busy.add")}
        </button>
      </div>

      {ranges.length > 0 && (
        <ul className="mt-4 space-y-1">
          {groupRanges(ranges).map((g) => (
            <li key={`${g.from}-${g.to}`} className="flex items-center justify-between gap-4 rounded-xl px-2 py-1 text-sm hover:bg-soft">
              <span className="min-w-0 truncate tabular-nums">
                {dayNames(g.days)} · {g.from === 0 && g.to === DAY_MIN ? t("settings.busy.allDay") : `${minToHHMM(g.from)}–${clock(g.to)}`}
              </span>
              <button
                type="button"
                onClick={() => onChange(paint(ranges, g.days, g.from, g.to, false))}
                aria-label={`${t("settings.busy.remove")}: ${dayNames(g.days)} ${clock(g.from)}–${clock(g.to)}`}
                className="shrink-0 rounded-full px-3 py-1 text-muted hover:text-danger"
              >
                {t("settings.busy.remove")}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
