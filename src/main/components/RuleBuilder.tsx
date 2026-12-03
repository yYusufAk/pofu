import { AnimatePresence, motion } from "motion/react";
import { soft } from "../../shared/motion";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { reminderPreview } from "../../shared/api";
import { minToHHMM } from "../../shared/format";
import { ALL_DAYS, MONTHS, WEEKDAYS, WEEKDAYS_MASK, WEEKEND_MASK, formatNext } from "../../shared/rules";
import type { NewReminder, Reminder, Rule } from "../../shared/types";
import { useApp } from "../store";
import DatePanel from "./DatePanel";

type Kind = "once" | "interval" | "weekly" | "monthly" | "goal";
type OnceDay = "today" | "tomorrow" | "pick";
type MonthlyKind = "day" | "last" | "nth" | "yearly";
const FLEX_CHOICES = [5, 10, 15, 30];

/** Kuralları alan sırası farketmeden karşılaştırır. */
export function sameRule(a: Rule, b: Rule): boolean {
  const norm = (r: Rule) => JSON.stringify(Object.fromEntries(Object.entries(r).sort(([x], [y]) => x.localeCompare(y))));
  return norm(a) === norm(b);
}

const toMin = (v: string) => {
  const [h, m] = v.split(":").map(Number);
  return h * 60 + m;
};

const field =
  "rounded-xl bg-soft px-3 py-2 text-[15px] tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-primary";

function Seg<T extends string>({ value, options, onChange, label }: { value: T; options: [T, string][]; onChange: (v: T) => void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="flex flex-wrap gap-1 rounded-2xl bg-soft p-1">
      {options.map(([v, text]) => (
        <button
          key={v}
          type="button"
          role="radio"
          aria-checked={value === v}
          onClick={() => onChange(v)}
          className={`rounded-xl px-3 py-1.5 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
            value === v ? "bg-card font-semibold text-ink shadow-[var(--shadow-soft)]" : "text-muted hover:text-ink"
          }`}
        >
          {text}
        </button>
      ))}
    </div>
  );
}

function DayPicker({ mask, onChange }: { mask: number; onChange: (m: number) => void }) {
  const { t } = useTranslation();
  const short = t("reminders.builder.dayShort", { returnObjects: true }) as string[];
  const presets: [number, string][] = [
    [ALL_DAYS, t("reminders.builder.days.all")],
    [WEEKDAYS_MASK, t("reminders.builder.days.weekdays")],
    [WEEKEND_MASK, t("reminders.builder.days.weekend")],
  ];
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {short.map((d, i) => {
        const on = (mask & (1 << i)) !== 0;
        return (
          <button
            key={d}
            type="button"
            aria-pressed={on}
            aria-label={WEEKDAYS[i]}
            onClick={() => {
              const next = mask ^ (1 << i);
              if (next !== 0) onChange(next);
            }}
            className={`h-9 w-11 rounded-xl text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
              on ? "bg-primary font-semibold text-on-primary" : "bg-soft text-muted hover:text-ink"
            }`}
          >
            {d}
          </button>
        );
      })}
      <span className="mx-1 h-5 w-px bg-line" aria-hidden="true" />
      {presets.map(([m, text]) => (
        <button key={text} type="button" onClick={() => onChange(m)} className="rounded-xl px-2 py-1 text-sm text-muted hover:text-primary">
          {text}
        </button>
      ))}
    </div>
  );
}

/** Formun başlangıç değerleri: yeni hatırlatıcıda varsayılanlar, düzenlemede mevcut kural. */
function initialState(r?: Reminder) {
  const s = {
    title: r?.title ?? "",
    kind: "once" as Kind,
    onceDay: "today" as OnceDay,
    picked: undefined as Date | undefined,
    onceAt: "20:00",
    every: 30,
    unit: "min" as "min" | "hour",
    allDay: false,
    from: "09:00",
    to: "22:00",
    days: ALL_DAYS,
    times: ["09:00"],
    mKind: "day" as MonthlyKind,
    mDay: 1,
    nth: 1,
    weekday: 0,
    month: 1,
    at: "09:00",
    perWeek: 3,
    flex: r?.flexMin != null,
    flexMin: r?.flexMin ?? 10,
  };
  const rule = r?.rule;
  if (!rule) return s;
  switch (rule.type) {
    case "once": {
      s.kind = "once";
      s.onceAt = minToHHMM(rule.time);
      const day = new Date(rule.year, rule.month - 1, rule.day);
      const today = new Date();
      today.setHours(0, 0, 0, 0);
      const diff = Math.round((day.getTime() - today.getTime()) / 86_400_000);
      if (diff === 0) s.onceDay = "today";
      else if (diff === 1) s.onceDay = "tomorrow";
      else {
        s.onceDay = "pick";
        s.picked = day;
      }
      break;
    }
    case "interval":
      s.kind = "interval";
      s.unit = rule.everyMin >= 60 && rule.everyMin % 60 === 0 ? "hour" : "min";
      s.every = s.unit === "hour" ? rule.everyMin / 60 : rule.everyMin;
      s.allDay = rule.fromMin === 0 && rule.toMin === 0;
      if (!s.allDay) {
        s.from = minToHHMM(rule.fromMin);
        s.to = minToHHMM(rule.toMin);
      }
      s.days = rule.days;
      break;
    case "weekly":
      s.kind = "weekly";
      s.days = rule.days;
      s.times = rule.times.map(minToHHMM);
      break;
    case "monthlyDay":
      Object.assign(s, { kind: "monthly", mKind: "day", mDay: rule.day, at: minToHHMM(rule.time) });
      break;
    case "monthlyLast":
      Object.assign(s, { kind: "monthly", mKind: "last", at: minToHHMM(rule.time) });
      break;
    case "monthlyNthWeekday":
      Object.assign(s, { kind: "monthly", mKind: "nth", nth: rule.nth, weekday: rule.weekday, at: minToHHMM(rule.time) });
      break;
    case "yearly":
      Object.assign(s, { kind: "monthly", mKind: "yearly", month: rule.month, mDay: rule.day, at: minToHHMM(rule.time) });
      break;
    case "goal":
      s.kind = "goal";
      s.perWeek = rule.perWeek;
      break;
  }
  return s;
}

/** `initial` verilirse mevcut hatırlatıcıyı düzenler; kural değişmediyse geçmiş "bir kez" de kaydedilebilir (sadece ad değişir). */
export default function RuleBuilder({ onSave, onCancel, initial }: { onSave: (r: NewReminder) => Promise<void>; onCancel: () => void; initial?: Reminder }) {
  const { t } = useTranslation();
  const [init] = useState(() => initialState(initial));
  const [title, setTitle] = useState(init.title);
  const { profile } = useApp();
  const [kind, setKind] = useState<Kind>(init.kind);
  // bir kez
  const [onceDay, setOnceDay] = useState<OnceDay>(init.onceDay);
  const [picked, setPicked] = useState<Date | undefined>(init.picked);
  const [panelOpen, setPanelOpen] = useState(false);
  const [onceAt, setOnceAt] = useState(init.onceAt);
  // aralık
  const [every, setEvery] = useState(init.every);
  const [unit, setUnit] = useState<"min" | "hour">(init.unit);
  const [allDay, setAllDay] = useState(init.allDay);
  const [from, setFrom] = useState(init.from);
  const [to, setTo] = useState(init.to);
  const [days, setDays] = useState(init.days);
  // belirli saatler
  const [times, setTimes] = useState<string[]>(init.times);
  // aylık / yıllık
  const [mKind, setMKind] = useState<MonthlyKind>(init.mKind);
  const [mDay, setMDay] = useState(init.mDay);
  const [nth, setNth] = useState(init.nth);
  const [weekday, setWeekday] = useState(init.weekday);
  const [month, setMonth] = useState(init.month);
  const [at, setAt] = useState(init.at);
  // hedef
  const [perWeek, setPerWeek] = useState(init.perWeek);
  // esneklik
  const [flex, setFlex] = useState(init.flex);
  const [flexMin, setFlexMin] = useState(init.flexMin);
  const [preview, setPreview] = useState<number[] | null>([]);
  const [saving, setSaving] = useState(false);

  const rule: Rule = useMemo(() => {
    switch (kind) {
      case "once": {
        const d = new Date();
        if (onceDay === "tomorrow") d.setDate(d.getDate() + 1);
        const day = onceDay === "pick" && picked ? picked : d;
        return { type: "once", year: day.getFullYear(), month: day.getMonth() + 1, day: day.getDate(), time: toMin(onceAt) };
      }
      case "interval":
        return {
          type: "interval",
          everyMin: Math.max(1, Math.min(1440, Math.round(every) * (unit === "hour" ? 60 : 1))),
          fromMin: allDay ? 0 : toMin(from),
          toMin: allDay ? 0 : toMin(to),
          days,
        };
      case "weekly":
        return { type: "weekly", days, times: [...new Set(times.map(toMin))] };
      case "monthly":
        if (mKind === "last") return { type: "monthlyLast", time: toMin(at) };
        if (mKind === "nth") return { type: "monthlyNthWeekday", nth, weekday, time: toMin(at) };
        if (mKind === "yearly") return { type: "yearly", month, day: mDay, time: toMin(at) };
        return { type: "monthlyDay", day: mDay, time: toMin(at) };
      case "goal":
        return { type: "goal", perWeek };
    }
  }, [kind, onceDay, picked, onceAt, every, unit, allDay, from, to, days, times, mKind, mDay, nth, weekday, month, at, perWeek]);

  useEffect(() => {
    let alive = true;
    reminderPreview(rule)
      .then((p) => alive && setPreview(p))
      .catch(() => alive && setPreview(null));
    return () => {
      alive = false;
    };
  }, [rule]);

  const unchanged = initial !== undefined && sameRule(rule, initial.rule);
  const blocked = preview === null && !unchanged;

  async function save() {
    if (!title.trim() || blocked) return;
    setSaving(true);
    try {
      await onSave({ title, rule, flexMin: kind !== "goal" && flex ? flexMin : null });
    } finally {
      setSaving(false);
    }
  }

  const now = new Date();
  const kinds: [Kind, string][] = (["once", "interval", "weekly", "monthly", "goal"] as Kind[]).map((k) => [k, t(`reminders.builder.kinds.${k}`)]);
  const monthlyKinds: [MonthlyKind, string][] = (["day", "last", "nth", "yearly"] as MonthlyKind[]).map((k) => [k, t(`reminders.builder.monthlyKinds.${k}`)]);
  const nthLabels = t("reminders.builder.nth", { returnObjects: true }) as string[];
  const onceDays: [OnceDay, string][] = (["today", "tomorrow", "pick"] as OnceDay[]).map((k) => [
    k,
    k === "pick" && picked ? picked.toLocaleDateString("tr-TR", { day: "numeric", month: "short" }) : t(`reminders.builder.onceDays.${k}`),
  ]);

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      className="rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]"
    >
      <label className="block text-sm font-semibold text-muted" htmlFor="reminder-title">
        {t("reminders.builder.titleLabel")}
      </label>
      <input
        id="reminder-title"
        autoFocus
        value={title}
        maxLength={120}
        onChange={(e) => setTitle(e.target.value)}
        placeholder={t("reminders.builder.titlePlaceholder")}
        className="mt-1 w-full rounded-2xl bg-soft px-4 py-3 text-[17px] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
      />

      <div className="mt-4">
        <Seg value={kind} options={kinds} onChange={setKind} label={t("reminders.builder.titleLabel")} />
      </div>

      <AnimatePresence mode="wait" initial={false}>
        <motion.div key={kind} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -4 }} transition={soft(0.2)} className="mt-4 space-y-3">
          {kind === "once" && (
            <>
              <div className="flex flex-wrap items-center gap-2 text-[15px]">
                <Seg
                  value={onceDay}
                  options={onceDays}
                  label={t("reminders.builder.kinds.once")}
                  onChange={(v) => {
                    setPanelOpen(v === "pick");
                    if (v !== "pick" || picked) setOnceDay(v);
                  }}
                />
                <span className="text-muted">{t("reminders.builder.at")}</span>
                <input type="time" value={onceAt} onChange={(e) => e.target.value && setOnceAt(e.target.value)} className={field} aria-label={t("reminders.builder.at")} />
              </div>
              <AnimatePresence initial={false}>
                {panelOpen && (
                  <DatePanel
                    initial={picked}
                    wakeMin={profile?.wakeMin ?? 7 * 60}
                    sleepMin={profile?.sleepMin ?? 23 * 60}
                    onPick={(d) => {
                      setPicked(d);
                      setOnceDay("pick");
                      setPanelOpen(false);
                    }}
                    onClose={() => setPanelOpen(false)}
                  />
                )}
              </AnimatePresence>
            </>
          )}

          {kind === "interval" && (
            <>
              <p className="flex flex-wrap items-center gap-2 text-[15px]">
                {t("reminders.builder.every")}
                <input
                  type="number"
                  min={1}
                  max={unit === "hour" ? 24 : 1440}
                  value={every}
                  onChange={(e) => setEvery(Number(e.target.value) || 1)}
                  aria-label={t("reminders.builder.every")}
                  className={`${field} w-20 text-center`}
                />
                <select value={unit} onChange={(e) => setUnit(e.target.value as "min" | "hour")} className={field} aria-label={t("reminders.builder.minutes")}>
                  <option value="min">{t("reminders.builder.minutes")}</option>
                  <option value="hour">{t("reminders.builder.hours")}</option>
                </select>
                {t("reminders.builder.everySuffix")}
              </p>
              <p className="flex flex-wrap items-center gap-2 text-[15px]">
                {!allDay && (
                  <>
                    <input type="time" value={from} onChange={(e) => e.target.value && setFrom(e.target.value)} className={field} aria-label={t("reminders.builder.between")} />
                    {t("reminders.builder.and")}
                    <input type="time" value={to} onChange={(e) => e.target.value && setTo(e.target.value)} className={field} aria-label={t("reminders.builder.between")} />
                    {t("reminders.builder.between")}
                  </>
                )}
                <label className="ml-1 flex items-center gap-2 text-sm text-muted">
                  <input type="checkbox" checked={allDay} onChange={(e) => setAllDay(e.target.checked)} className="accent-[var(--color-primary)]" />
                  {t("reminders.builder.allDay")}
                </label>
              </p>
              <DayPicker mask={days} onChange={setDays} />
            </>
          )}

          {kind === "weekly" && (
            <>
              <DayPicker mask={days} onChange={setDays} />
              <div className="flex flex-wrap items-center gap-2">
                {times.map((tm, i) => (
                  <span key={i} className="flex items-center gap-1">
                    <input
                      type="time"
                      value={tm}
                      aria-label={t("reminders.builder.at")}
                      onChange={(e) => e.target.value && setTimes(times.map((x, j) => (j === i ? e.target.value : x)))}
                      className={field}
                    />
                    {times.length > 1 && (
                      <button
                        type="button"
                        aria-label={t("reminders.builder.removeTime")}
                        onClick={() => setTimes(times.filter((_, j) => j !== i))}
                        className="grid h-8 w-8 place-items-center rounded-full text-muted hover:bg-soft hover:text-danger"
                      >
                        ×
                      </button>
                    )}
                  </span>
                ))}
                <button type="button" onClick={() => setTimes([...times, minToHHMM((toMin(times[times.length - 1]) + 60) % 1440)])} className="rounded-xl px-3 py-2 text-sm text-primary hover:bg-soft">
                  + {t("reminders.builder.addTime")}
                </button>
              </div>
            </>
          )}

          {kind === "monthly" && (
            <>
              <Seg value={mKind} options={monthlyKinds} onChange={setMKind} label={t("reminders.builder.kinds.monthly")} />
              <p className="flex flex-wrap items-center gap-2 text-[15px]">
                {(mKind === "day" || mKind === "yearly") && (
                  <select value={mDay} onChange={(e) => setMDay(Number(e.target.value))} className={field} aria-label={t("reminders.builder.dayOfMonth")}>
                    {Array.from({ length: 31 }, (_, i) => i + 1).map((d) => (
                      <option key={d} value={d}>
                        {d}
                      </option>
                    ))}
                  </select>
                )}
                {mKind === "yearly" && (
                  <select value={month} onChange={(e) => setMonth(Number(e.target.value))} className={field} aria-label={MONTHS[month - 1]}>
                    {MONTHS.map((m, i) => (
                      <option key={m} value={i + 1}>
                        {m}
                      </option>
                    ))}
                  </select>
                )}
                {mKind === "nth" && (
                  <>
                    <select value={nth} onChange={(e) => setNth(Number(e.target.value))} className={field} aria-label={nthLabels[nth - 1]}>
                      {nthLabels.map((l, i) => (
                        <option key={l} value={i + 1}>
                          {l}
                        </option>
                      ))}
                    </select>
                    <select value={weekday} onChange={(e) => setWeekday(Number(e.target.value))} className={field} aria-label={WEEKDAYS[weekday]}>
                      {WEEKDAYS.map((w, i) => (
                        <option key={w} value={i}>
                          {w}
                        </option>
                      ))}
                    </select>
                  </>
                )}
                <span className="text-muted">{t("reminders.builder.at")}</span>
                <input type="time" value={at} onChange={(e) => e.target.value && setAt(e.target.value)} className={field} aria-label={t("reminders.builder.at")} />
              </p>
            </>
          )}

          {kind === "goal" && (
            <>
              <p className="flex items-center gap-3 text-[15px]">
                {t("reminders.builder.perWeek")}
                <span className="flex items-center rounded-xl bg-soft">
                  <button type="button" aria-label="-" onClick={() => setPerWeek(Math.max(1, perWeek - 1))} className="h-9 w-9 rounded-xl text-lg text-muted hover:text-ink">
                    −
                  </button>
                  <span className="w-8 text-center font-display text-lg font-bold tabular-nums">{perWeek}</span>
                  <button type="button" aria-label="+" onClick={() => setPerWeek(Math.min(7, perWeek + 1))} className="h-9 w-9 rounded-xl text-lg text-muted hover:text-ink">
                    +
                  </button>
                </span>
                {t("reminders.builder.times")}
              </p>
              <p className="text-sm text-muted">{t("reminders.goalHint")}</p>
            </>
          )}
        </motion.div>
      </AnimatePresence>

      {kind !== "goal" && (
        <div className="mt-4 flex flex-wrap items-center gap-3 border-t border-line pt-4">
          <label className="flex items-center gap-2 text-[15px]">
            <input type="checkbox" checked={flex} onChange={(e) => setFlex(e.target.checked)} className="h-4 w-4 accent-[var(--color-primary)]" />
            {t("reminders.builder.flex")}
          </label>
          {flex && (
            <select value={flexMin} onChange={(e) => setFlexMin(Number(e.target.value))} className={field} aria-label={t("reminders.builder.flex")}>
              {FLEX_CHOICES.map((m) => (
                <option key={m} value={m}>
                  {t("reminders.builder.flexMinutes", { n: m })}
                </option>
              ))}
            </select>
          )}
          {flex && <span className="text-sm text-muted">{t("reminders.builder.flexHint")}</span>}
        </div>
      )}

      <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
        <p className={`text-sm ${blocked ? "text-danger" : "text-muted"}`} aria-live="polite">
          {preview === null && unchanged
            ? ""
            : preview === null
            ? t(kind === "once" ? "reminders.builder.oncePast" : "reminders.builder.invalid")
            : preview.length > 0
              ? t("reminders.builder.preview", { list: preview.map((p) => formatNext(p, now)).join(", ") })
              : ""}
        </p>
        <div className="flex gap-2">
          <button type="button" onClick={onCancel} className="rounded-full px-4 py-2.5 text-muted hover:text-ink">
            {t("reminders.builder.cancel")}
          </button>
          <button
            type="submit"
            disabled={!title.trim() || blocked || saving}
            className="rounded-full bg-primary px-6 py-2.5 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
          >
            {t("reminders.builder.save")}
          </button>
        </div>
      </div>
    </form>
  );
}
