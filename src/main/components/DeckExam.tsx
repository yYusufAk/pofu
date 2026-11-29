import { AnimatePresence } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { deckSetExam } from "../../shared/api";
import { stamp } from "../../shared/download";
import type { Deck } from "../../shared/types";
import { useApp } from "../store";
import DatePanel from "./DatePanel";

export function parseDay(day: string): Date {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y, m - 1, d);
}

/** Kategorinin sınav tarihi: ekle, değiştir, kaldır. */
export default function DeckExam({ deck }: { deck: Deck }) {
  const { t } = useTranslation();
  const profile = useApp((s) => s.profile);
  const [open, setOpen] = useState(false);
  const day = deck.examDay ? parseDay(deck.examDay) : undefined;
  const upcoming = deck.exam !== null;

  async function save(value: string | null) {
    setOpen(false);
    await deckSetExam(deck.name, value).catch(() => undefined);
  }

  const left = (n: number) => (n === 0 ? t("memory.exam.today") : n === 1 ? t("memory.exam.tomorrow") : t("memory.exam.left", { count: n }));
  const label =
    upcoming && day && deck.exam
      ? t("memory.exam.chip", { date: day.toLocaleDateString("tr-TR", { day: "numeric", month: "long" }), left: left(deck.exam.daysLeft) })
      : deck.examDay
        ? t("memory.exam.past")
        : t("memory.exam.add");

  return (
    <>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className={`h-8 rounded-full px-3 ${upcoming ? "bg-sun/25 font-medium text-ink hover:bg-sun/40" : "text-muted hover:bg-card hover:text-ink"}`}
      >
        {label}
      </button>
      {deck.examDay && (
        <button type="button" onClick={() => void save(null)} className="h-8 rounded-full px-3 text-muted hover:bg-card hover:text-ink">
          {t("memory.exam.remove")}
        </button>
      )}
      <AnimatePresence initial={false}>
        {open && (
          <div className="w-full rounded-2xl bg-card pt-1 shadow-[var(--shadow-soft)]">
            <DatePanel
              initial={upcoming ? day : undefined}
              wakeMin={profile?.wakeMin ?? 7 * 60}
              sleepMin={profile?.sleepMin ?? 23 * 60}
              onPick={(d) => void save(stamp(d))}
              onClose={() => setOpen(false)}
            />
          </div>
        )}
      </AnimatePresence>
    </>
  );
}
