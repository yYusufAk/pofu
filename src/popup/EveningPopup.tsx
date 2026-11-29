import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { soft } from "../shared/motion";
import type { Task } from "../shared/types";
import TaskPicker from "./TaskPicker";

const SHOWN_DONE = 3;

interface Props {
  done: string[];
  cards: number;
  focusMin: number;
  tasks: Task[];
  celebrating: boolean;
  onSave: (taskId: string, firstStep: string, whenWhere: string) => void;
  onLater: () => void;
  onSkip: () => void;
}

const field = "w-full rounded-2xl bg-soft px-4 py-2 text-[15px] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary";

/** Akşam kapanışı: günün özeti ve yarının ilk adımı. Boş günde suçlama yok. */
export default function EveningPopup({ done, cards, focusMin, tasks, celebrating, onSave, onLater, onSkip }: Props) {
  const { t } = useTranslation();
  const [list, setList] = useState(tasks);
  const [id, setId] = useState<string | null>(null);
  const [step, setStep] = useState("");
  const [where, setWhere] = useState("");

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onLater();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onLater]);

  function choose(next: string | undefined, from: Task[]) {
    const task = from.find((x) => x.id === next);
    setId(task?.id ?? null);
    setStep(task?.firstStep ?? "");
    setWhere(task?.whenWhere ?? "");
  }

  const stats = [cards > 0 && t("ritual.evening.cards", { count: cards }), focusMin > 0 && t("ritual.evening.focus", { count: focusMin })].filter(Boolean).join(" · ");

  return (
    <div>
      <p className="font-display text-[15px] font-bold text-primary-strong">{celebrating ? t("ritual.evening.saved") : t("ritual.evening.kicker")}</p>
      <h1 className="mt-1 text-[24px] font-extrabold leading-tight">{done.length > 0 ? t("ritual.evening.title", { count: done.length }) : t("ritual.evening.titleNone")}</h1>
      {stats && <p className="mt-1 text-[15px] text-muted">{stats}</p>}
      {done.length > 0 && !id && (
        <ul className="mt-2 text-sm text-muted">
          {done.slice(0, SHOWN_DONE).map((x, i) => (
            <li key={i} className="flex gap-2">
              <span className="text-success" aria-hidden="true">
                ✓
              </span>
              <span className="truncate">{x}</span>
            </li>
          ))}
          {done.length > SHOWN_DONE && <li className="pl-5">{t("ritual.evening.more", { count: done.length - SHOWN_DONE })}</li>}
        </ul>
      )}
      <p className="mb-2 mt-4 font-semibold">{t("ritual.evening.question")}</p>
      <TaskPicker
        tasks={list}
        selected={id ? [id] : []}
        max={1}
        maxHeight={id ? 84 : 126}
        label={t("ritual.evening.question")}
        onChange={(ids) => choose(ids[0], list)}
        onAdded={(x) => {
          const next = [x, ...list];
          setList(next);
          choose(x.id, next);
        }}
      />
      <AnimatePresence initial={false}>
        {id && (
          <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={soft(0.24)} className="overflow-hidden">
            <div className="space-y-2 pt-3">
              <input value={step} maxLength={200} onChange={(e) => setStep(e.target.value)} placeholder={t("ritual.evening.step")} aria-label={t("ritual.evening.step")} className={field} />
              <input value={where} maxLength={200} onChange={(e) => setWhere(e.target.value)} placeholder={t("ritual.evening.where")} aria-label={t("ritual.evening.where")} className={field} />
            </div>
          </motion.div>
        )}
      </AnimatePresence>
      <button
        type="button"
        disabled={!id || celebrating}
        onClick={() => id && onSave(id, step, where)}
        className="mt-4 w-full rounded-full bg-primary py-3 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
      >
        {t("ritual.evening.save")}
      </button>
      <div className="mt-1 flex justify-center gap-2">
        <button type="button" onClick={onLater} className="rounded-full px-4 py-1.5 text-sm text-muted hover:text-ink">
          {t("ritual.later")}
        </button>
        <button type="button" onClick={onSkip} className="rounded-full px-4 py-1.5 text-sm text-muted hover:text-ink">
          {t("ritual.skip")}
        </button>
      </div>
    </div>
  );
}
