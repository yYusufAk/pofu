import { AnimatePresence } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { onQuickAddFocus, taskCreate } from "../../shared/api";
import { type DueChip, dueFromChip } from "../../shared/due";
import type { Difficulty } from "../../shared/types";
import DatePanel from "./DatePanel";
import DifficultyDot from "./DifficultyDot";

const difficulties: Difficulty[] = ["easy", "medium", "hard"];
const chips: DueChip[] = ["today", "tomorrow", "thisWeek", "pick"];

export default function QuickAdd({ wakeMin, sleepMin }: { wakeMin: number; sleepMin: number }) {
  const { t } = useTranslation();
  const input = useRef<HTMLInputElement>(null);
  const [title, setTitle] = useState("");
  const [difficulty, setDifficulty] = useState<Difficulty>("medium");
  const [chip, setChip] = useState<DueChip | null>(null);
  const [picked, setPicked] = useState<Date | undefined>();
  const [panelOpen, setPanelOpen] = useState(false);

  useEffect(() => {
    input.current?.focus();
    const un = onQuickAddFocus(() => input.current?.focus());
    return () => void un.then((f) => f());
  }, []);

  async function submit() {
    if (!title.trim()) return;
    const dueAt = chip ? dueFromChip(chip, new Date(), wakeMin, sleepMin, picked) : null;
    await taskCreate({ title, difficulty, dueAt });
    setTitle("");
    setChip(null);
    setPicked(undefined);
    setPanelOpen(false);
    setDifficulty("medium");
    input.current?.focus();
  }

  // Fareyle çip seçmek odağı yazı alanından almasın; ardından Enter görevi kaydetsin.
  function keepInputFocus(e: React.MouseEvent) {
    e.preventDefault();
  }

  function pickChip(c: DueChip) {
    if (c === "pick") {
      if (panelOpen) input.current?.focus(); // panel kapanırken odak boşa düşmesin
      setPanelOpen(!panelOpen);
      return;
    }
    setPanelOpen(false);
    setChip(chip === c ? null : c);
  }

  return (
    <form
      className="mt-8 rounded-[var(--radius-card)] bg-card p-2 shadow-[var(--shadow-soft)] ring-primary/50 focus-within:ring-2"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <input
        ref={input}
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        maxLength={300}
        placeholder={t("today.addPlaceholder")}
        aria-label={t("today.addPlaceholder")}
        className="w-full rounded-2xl bg-transparent px-4 py-3 text-[17px] outline-none placeholder:text-muted/70"
      />
      <div className="flex flex-wrap items-center gap-1.5 px-2 pb-1">
        <div role="radiogroup" aria-label={t("difficulty.medium")} className="flex items-center gap-1">
          {difficulties.map((d) => (
            <button
              key={d}
              type="button"
              role="radio"
              aria-checked={difficulty === d}
              onMouseDown={keepInputFocus}
              onClick={() => setDifficulty(d)}
              className={`flex h-8 items-center gap-2 rounded-full px-3 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
                difficulty === d ? "bg-soft text-ink" : "text-muted hover:text-ink"
              }`}
            >
              <DifficultyDot value={d} muted={difficulty !== d} />
              {t(`difficulty.${d}`)}
            </button>
          ))}
        </div>
        <span className="mx-1 h-5 w-px bg-line" aria-hidden="true" />
        {chips.map((c) => {
          const active = chip === c;
          const label = c === "pick" && active && picked ? picked.toLocaleDateString("tr-TR", { day: "numeric", month: "short" }) : t(`due.${c}`);
          return (
            <button
              key={c}
              type="button"
              aria-pressed={active}
              aria-expanded={c === "pick" ? panelOpen : undefined}
              onMouseDown={keepInputFocus}
              onClick={() => pickChip(c)}
              className={`h-8 rounded-full px-3 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
                active ? "bg-primary text-on-primary" : "text-muted hover:text-ink"
              }`}
            >
              {label}
            </button>
          );
        })}
      </div>
      <AnimatePresence initial={false}>
        {panelOpen && (
          <DatePanel
            initial={picked}
            wakeMin={wakeMin}
            sleepMin={sleepMin}
            onPick={(d) => {
              setPicked(d);
              setChip("pick");
              setPanelOpen(false);
              input.current?.focus();
            }}
            onClose={() => {
              setPanelOpen(false);
              input.current?.focus();
            }}
          />
        )}
      </AnimatePresence>
    </form>
  );
}
