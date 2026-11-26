import { motion } from "motion/react";
import { soft } from "../../shared/motion";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { parseDayMonth } from "../../shared/dayMonth";

const box =
  "rounded-xl bg-soft px-2 py-2 text-center font-display text-lg font-bold tabular-nums outline-none transition-shadow placeholder:font-normal placeholder:text-muted/60 focus-visible:ring-2 focus-visible:ring-primary";

/**
 * Takvim açmadan, sayıyla tarih girişi: Gün · Ay · (Yıl). İki hane yazınca sonraki kutuya geçer.
 * Enter onaylar, Esc kapatır.
 */
export default function DatePanel({ initial, onPick, onClose }: { initial?: Date; onPick: (d: Date) => void; onClose: () => void }) {
  const { t } = useTranslation();
  const now = new Date();
  const [day, setDay] = useState(initial ? String(initial.getDate()) : "");
  const [month, setMonth] = useState(initial ? String(initial.getMonth() + 1) : "");
  const [year, setYear] = useState(initial && initial.getFullYear() !== now.getFullYear() ? String(initial.getFullYear()) : "");
  const [error, setError] = useState<string | null>(null);
  const monthRef = useRef<HTMLInputElement>(null);
  const yearRef = useRef<HTMLInputElement>(null);

  const result = parseDayMonth(day, month, year, now);
  const preview = result.ok ? result.date.toLocaleDateString("tr-TR", { weekday: "long", day: "numeric", month: "long", year: "numeric" }) : null;

  function confirm() {
    if (result.ok) onPick(result.date);
    else setError(t(`datePanel.${result.error}`));
  }

  function field(value: string, set: (v: string) => void, max: number, next?: React.RefObject<HTMLInputElement | null>) {
    return (e: React.ChangeEvent<HTMLInputElement>) => {
      const v = e.target.value.replace(/\D/g, "").slice(0, max);
      set(v);
      setError(null);
      if (next && v.length === max && value.length < max) next.current?.focus();
    };
  }

  function keys(e: React.KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      confirm();
    } else if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  }

  return (
    <motion.div
      initial={{ opacity: 0, height: 0 }}
      animate={{ opacity: 1, height: "auto" }}
      exit={{ opacity: 0, height: 0 }}
      transition={soft(0.24)}
      className="overflow-hidden"
    >
      <div className="mx-2 mb-2 mt-1 flex flex-wrap items-end gap-3 rounded-2xl border border-line px-4 py-3" onKeyDown={keys}>
        <label className="flex flex-col gap-1 text-xs text-muted">
          {t("datePanel.day")}
          <input autoFocus inputMode="numeric" value={day} onChange={field(day, setDay, 2, monthRef)} placeholder={String(now.getDate())} className={`${box} w-14`} />
        </label>
        <span className="pb-2.5 text-lg text-muted" aria-hidden="true">
          .
        </span>
        <label className="flex flex-col gap-1 text-xs text-muted">
          {t("datePanel.month")}
          <input ref={monthRef} inputMode="numeric" value={month} onChange={field(month, setMonth, 2, yearRef)} placeholder={String(now.getMonth() + 1)} className={`${box} w-14`} />
        </label>
        <span className="pb-2.5 text-lg text-muted" aria-hidden="true">
          .
        </span>
        <label className="flex flex-col gap-1 text-xs text-muted">
          {t("datePanel.year")}
          <input ref={yearRef} inputMode="numeric" value={year} onChange={field(year, setYear, 4)} placeholder={String(now.getFullYear())} className={`${box} w-20`} />
        </label>
        <div className="ml-auto flex flex-col items-end gap-1.5">
          <p className={`text-sm ${error ? "text-danger" : "text-muted"}`} role={error ? "alert" : undefined} aria-live="polite">
            {error ?? preview ?? t("datePanel.hint")}
          </p>
          <div className="flex gap-1">
            <button type="button" onClick={onClose} className="h-8 rounded-full px-3 text-sm text-muted hover:text-ink">
              {t("datePanel.cancel")}
            </button>
            <button type="button" onClick={confirm} className="h-8 rounded-full bg-primary px-4 text-sm font-semibold text-on-primary transition-transform hover:scale-[1.03] active:scale-[0.97]">
              {t("datePanel.ok")}
            </button>
          </div>
        </div>
      </div>
    </motion.div>
  );
}
