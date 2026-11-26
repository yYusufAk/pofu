import { motion } from "motion/react";
import { soft } from "../../shared/motion";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { parseDayMonth } from "../../shared/dayMonth";
import { awakeDayDate } from "../../shared/due";

const box =
  "rounded-xl bg-soft px-2 py-2 text-center font-display text-lg font-bold tabular-nums outline-none transition-shadow placeholder:font-normal placeholder:text-muted/60 focus-visible:ring-2 focus-visible:ring-primary";

/**
 * Takvim açmadan, sayıyla tarih girişi: Gün · Ay · (Yıl). İki hane yazınca sonraki kutuya geçer.
 * Enter onaylar, Esc kapatır.
 */
export default function DatePanel({
  initial,
  wakeMin,
  sleepMin,
  onPick,
  onClose,
}: {
  initial?: Date;
  wakeMin: number;
  sleepMin: number;
  onPick: (d: Date) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const now = awakeDayDate(new Date(), wakeMin, sleepMin);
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

  /**
   * Sayı kutusu: iki hane dolunca ya da ilk rakam tek başına anlamlıysa (gün 4–9, ay 2–9) sonraki kutuya geçer.
   * Nokta, eğik çizgi, tire ve boşluk da sonraki kutuya geçirir.
   */
  function field(value: string, set: (v: string) => void, max: number, maxFirstDigit: number, next?: React.RefObject<HTMLInputElement | null>) {
    return {
      value,
      onChange: (e: React.ChangeEvent<HTMLInputElement>) => {
        const v = e.target.value.replace(/\D/g, "").slice(0, max);
        set(v);
        setError(null);
        const done = v.length === max || (v.length === 1 && Number(v) > maxFirstDigit);
        if (next && done && v.length > value.length) next.current?.focus();
      },
      // Odaklanınca içerik seçilir: yeniden açınca yazılan, eski değerin sonuna eklenmez, yerine geçer.
      onFocus: (e: React.FocusEvent<HTMLInputElement>) => e.target.select(),
      onKeyDown: (e: React.KeyboardEvent<HTMLInputElement>) => {
        if (next && [".", "/", "-", " "].includes(e.key)) {
          e.preventDefault();
          next.current?.focus();
        }
      },
    };
  }

  function keys(e: React.KeyboardEvent) {
    // Enter sadece sayı kutularında onaylar; düğmelerde (Vazgeç/Tamam) kendi işini yapsın.
    if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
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
          <input autoFocus inputMode="numeric" {...field(day, setDay, 2, 3, monthRef)} placeholder={String(now.getDate())} className={`${box} w-14`} />
        </label>
        <span className="pb-2.5 text-lg text-muted" aria-hidden="true">
          .
        </span>
        <label className="flex flex-col gap-1 text-xs text-muted">
          {t("datePanel.month")}
          <input ref={monthRef} inputMode="numeric" {...field(month, setMonth, 2, 1, yearRef)} placeholder={String(now.getMonth() + 1)} className={`${box} w-14`} />
        </label>
        <span className="pb-2.5 text-lg text-muted" aria-hidden="true">
          .
        </span>
        <label className="flex flex-col gap-1 text-xs text-muted">
          {t("datePanel.year")}
          <input ref={yearRef} inputMode="numeric" {...field(year, setYear, 4, 9)} placeholder={String(now.getFullYear())} className={`${box} w-20`} />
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
