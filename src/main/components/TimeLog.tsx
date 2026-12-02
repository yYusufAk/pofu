import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { taskLogTime } from "../../shared/api";
import { formatMinutes } from "../../shared/format";
import { soft } from "../../shared/motion";
import { create } from "zustand";

/** Az önce bitirilen iş: süre sorusu liste değişse de ekranda kalsın. */
type JustDone = { id: string; title: string; /** Sayaçla ölçülen dakika: varsa sorulmaz. */ measured?: number };
export const useJustDone = create<{ task: JustDone | null }>(() => ({ task: null }));
export const markJustDone = (task: JustDone | null) => useJustDone.setState({ task });

function Measured({ minutes }: { minutes: number }) {
  const { t } = useTranslation();
  useEffect(() => {
    const id = setTimeout(() => markJustDone(null), 5000);
    return () => clearTimeout(id);
  }, []);
  return <p className="px-4 py-1.5 text-sm text-muted">{t("today.time.measured", { time: formatMinutes(minutes) })}</p>;
}

/** Bugün ekranında, listelerin üstünde: "✓ X bitti · Ne kadar sürdü?" */
export function JustDoneBar() {
  const task = useJustDone((s) => s.task);
  return (
    <AnimatePresence>
      {task && (
        <motion.div key={task.id} initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={soft(0.2)} className="mt-4 rounded-2xl bg-card py-2 shadow-[var(--shadow-soft)]">
          <p className="truncate px-4 pt-1 text-sm font-semibold text-success">✓ {task.title}</p>
          {task.measured ? <Measured minutes={task.measured} /> : <TimeLog taskId={task.id} onClose={() => markJustDone(null)} />}
        </motion.div>
      )}
    </AnimatePresence>
  );
}

const QUICK = [15, 30, 60, 120];

/** "Ne kadar sürdü?" — isteğe bağlı; dokunulmazsa kendiliğinden kapanır. */
export default function TimeLog({ taskId, onClose, autoCloseMs = 9000 }: { taskId: string; onClose: () => void; autoCloseMs?: number }) {
  const { t } = useTranslation();
  const [custom, setCustom] = useState("");
  const [touched, setTouched] = useState(false);

  useEffect(() => {
    if (touched) return;
    const id = setTimeout(onClose, autoCloseMs);
    return () => clearTimeout(id);
  }, [touched, onClose, autoCloseMs]);

  async function save(min: number) {
    if (min >= 1) await taskLogTime(taskId, Math.round(min)).catch(() => undefined);
    onClose();
  }

  return (
    <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={soft(0.22)} className="overflow-hidden">
      <div className="flex flex-wrap items-center gap-1.5 px-3 py-1.5" onPointerDown={() => setTouched(true)} onFocus={() => setTouched(true)}>
        <span className="mr-1 text-sm text-muted">{t("today.time.question")}</span>
        {QUICK.map((m) => (
          <button key={m} type="button" onClick={() => void save(m)} className="rounded-full bg-soft px-3 py-1 text-sm hover:bg-line">
            {m < 60 ? t("today.time.min", { n: m }) : t("today.time.hour", { n: m / 60 })}
          </button>
        ))}
        <form
          className="flex items-center gap-1"
          onSubmit={(e) => {
            e.preventDefault();
            void save(Number(custom));
          }}
        >
          <input
            inputMode="numeric"
            value={custom}
            onChange={(e) => setCustom(e.target.value.replace(/\D/g, "").slice(0, 4))}
            placeholder={t("today.time.custom")}
            aria-label={t("today.time.custom")}
            className="w-20 rounded-full bg-soft px-3 py-1 text-sm tabular-nums outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
          />
          {custom && (
            <button type="submit" className="rounded-full bg-primary px-3 py-1 text-sm font-semibold text-on-primary">
              {t("today.time.save")}
            </button>
          )}
        </form>
        <button type="button" onClick={onClose} className="rounded-full px-2 py-1 text-sm text-muted hover:text-ink">
          {t("today.time.skip")}
        </button>
      </div>
    </motion.div>
  );
}
