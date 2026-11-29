import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { taskUpdate } from "../../shared/api";
import { type DueChip, awakeDayDate, dueFromChip } from "../../shared/due";
import { soft } from "../../shared/motion";
import type { Difficulty, Task } from "../../shared/types";
import { useApp } from "../store";
import DatePanel from "./DatePanel";
import DifficultyDot from "./DifficultyDot";

const difficulties: Difficulty[] = ["easy", "medium", "hard"];
const chips: Exclude<DueChip, "pick">[] = ["today", "tomorrow", "thisWeek"];
const field = "w-full rounded-xl bg-soft px-3 py-2 text-[15px] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary";
const chipCls = (on: boolean) =>
  `h-8 rounded-full px-3 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${on ? "bg-primary text-on-primary" : "text-muted hover:text-ink"}`;

/** Görevin satır içi düzenleyicisi: başlık, zorluk, tarih, ilk adım ve "ne zaman, nerede". */
export default function TaskEditor({ task, onClose }: { task: Task; onClose: () => void }) {
  const { t } = useTranslation();
  const profile = useApp((s) => s.profile);
  const wakeMin = profile?.wakeMin ?? 7 * 60;
  const sleepMin = profile?.sleepMin ?? 23 * 60;
  const [title, setTitle] = useState(task.title);
  const [difficulty, setDifficulty] = useState(task.difficulty);
  const [dueAt, setDueAt] = useState(task.dueAt);
  const [chip, setChip] = useState<DueChip | null>(task.dueAt === null ? null : "pick");
  const [panelOpen, setPanelOpen] = useState(false);
  const [firstStep, setFirstStep] = useState(task.firstStep ?? "");
  const [whenWhere, setWhenWhere] = useState(task.whenWhere ?? "");
  const [error, setError] = useState(false);

  // Son an o günün yatış saatidir (gece yarısını geçebilir): hangi uyanık güne ait olduğuna bakılır.
  const dueDay = dueAt === null ? undefined : awakeDayDate(new Date(dueAt * 1000 - 60_000), wakeMin, sleepMin);

  async function save() {
    if (!title.trim()) return;
    try {
      await taskUpdate(task.id, {
        title,
        difficulty,
        dueAt,
        firstStep: firstStep.trim() || null,
        whenWhere: whenWhere.trim() || null,
      });
      onClose();
    } catch {
      setError(true);
    }
  }

  function pick(c: Exclude<DueChip, "pick">) {
    setPanelOpen(false);
    setChip(c);
    setDueAt(dueFromChip(c, new Date(), wakeMin, sleepMin));
  }

  return (
    <motion.form
      initial={{ opacity: 0, height: 0 }}
      animate={{ opacity: 1, height: "auto" }}
      exit={{ opacity: 0, height: 0 }}
      transition={soft(0.24)}
      className="overflow-hidden"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      onKeyDown={(e) => {
        // Tarih panelinin kendi Esc'i paneli kapatır; formunki düzenlemeyi.
        if (e.key === "Escape" && !e.defaultPrevented) {
          e.preventDefault();
          onClose();
        }
      }}
    >
      <div className="space-y-3 rounded-2xl bg-card px-4 pb-4 pt-2 shadow-[var(--shadow-soft)]">
        <input autoFocus value={title} maxLength={300} onChange={(e) => setTitle(e.target.value)} aria-label={t("today.edit.title")} className={`${field} font-medium`} />
        <div className="flex flex-wrap items-center gap-1.5">
          <div role="radiogroup" aria-label={t("today.edit.difficulty")} className="flex items-center gap-1">
            {difficulties.map((d) => (
              <button
                key={d}
                type="button"
                role="radio"
                aria-checked={difficulty === d}
                onClick={() => setDifficulty(d)}
                className={`flex h-8 items-center gap-2 rounded-full px-3 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${difficulty === d ? "bg-soft text-ink" : "text-muted hover:text-ink"}`}
              >
                <DifficultyDot value={d} muted={difficulty !== d} />
                {t(`difficulty.${d}`)}
              </button>
            ))}
          </div>
          <span className="mx-1 h-5 w-px bg-line" aria-hidden="true" />
          {chips.map((c) => (
            <button key={c} type="button" aria-pressed={chip === c} onClick={() => pick(c)} className={chipCls(chip === c)}>
              {t(`due.${c}`)}
            </button>
          ))}
          <button type="button" aria-pressed={chip === "pick"} aria-expanded={panelOpen} onClick={() => setPanelOpen(!panelOpen)} className={chipCls(chip === "pick")}>
            {chip === "pick" && dueDay ? dueDay.toLocaleDateString("tr-TR", { day: "numeric", month: "short" }) : t("due.pick")}
          </button>
          <button
            type="button"
            aria-pressed={dueAt === null}
            onClick={() => {
              setPanelOpen(false);
              setChip(null);
              setDueAt(null);
            }}
            className={chipCls(dueAt === null)}
          >
            {t("today.edit.noDate")}
          </button>
        </div>
        <AnimatePresence initial={false}>
          {panelOpen && (
            <DatePanel
              initial={dueDay}
              wakeMin={wakeMin}
              sleepMin={sleepMin}
              onPick={(d) => {
                setDueAt(dueFromChip("pick", new Date(), wakeMin, sleepMin, d));
                setChip("pick");
                setPanelOpen(false);
              }}
              onClose={() => setPanelOpen(false)}
            />
          )}
        </AnimatePresence>
        <label className="block text-sm text-muted">
          {t("today.edit.firstStep")}
          <input value={firstStep} maxLength={200} onChange={(e) => setFirstStep(e.target.value)} placeholder={t("today.edit.firstStepPlaceholder")} className={`${field} mt-1 text-ink`} />
        </label>
        <label className="block text-sm text-muted">
          {t("today.edit.whenWhere")}
          <input value={whenWhere} maxLength={200} onChange={(e) => setWhenWhere(e.target.value)} placeholder={t("today.edit.whenWherePlaceholder")} className={`${field} mt-1 text-ink`} />
        </label>
        <div className="flex items-center justify-end gap-2">
          <p className="mr-auto text-sm text-muted">{error ? <span className="text-danger">{t("today.edit.error")}</span> : t("today.edit.hint")}</p>
          <button type="button" onClick={onClose} className="rounded-full px-4 py-2 text-sm text-muted hover:text-ink">
            {t("today.edit.cancel")}
          </button>
          <button
            type="submit"
            disabled={!title.trim()}
            className="rounded-full bg-primary px-5 py-2 text-sm font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
          >
            {t("today.edit.save")}
          </button>
        </div>
      </div>
    </motion.form>
  );
}
