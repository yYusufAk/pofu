import { motion } from "motion/react";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Task } from "../shared/types";
import { enterStartsTask } from "./keys";
import type { Mode } from "./PopupApp";

interface Props {
  task: Task;
  mode: Mode;
  children?: ReactNode;
  onStarted: () => void;
  onDone: () => void;
  onSnoozeOpen: () => void;
  onNotToday: () => void;
  onDelete: () => void;
  onEscape: () => void;
}

export default function TaskPopup({ task, mode, children, onStarted, onDone, onSnoozeOpen, onNotToday, onDelete, onEscape }: Props) {
  const { t } = useTranslation();
  const [menu, setMenu] = useState(false);
  const celebrating = mode === "celebrating";

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onEscape();
      if (mode === "main" && enterStartsTask(e.key, e.target)) onStarted();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [mode, onEscape, onStarted]);

  // Plan (ne zaman, nerede) varsa hatırlatılır: "X olunca Y yaparım" başlamayı kolaylaştırır.
  const sub = task.firstStep ? t("popup.firstStep", { step: task.firstStep }) : task.whenWhere ? t("popup.plan", { plan: task.whenWhere }) : t("popup.nudge");

  return (
    <div>
      <div className="flex items-start justify-between gap-3">
        <p className="font-display text-[15px] font-bold text-primary-strong">{celebrating ? t("popup.great") : t("popup.hello")}</p>
        <div className="relative">
          <button
            type="button"
            aria-label={t("popup.more")}
            aria-expanded={menu}
            onClick={() => setMenu(!menu)}
            className="-mr-2 -mt-2 grid h-9 w-9 place-items-center rounded-full text-muted hover:bg-soft hover:text-ink"
          >
            <svg width={20} height={20} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={3} strokeLinecap="round" aria-hidden="true">
              <path d="M6 12h.01M12 12h.01M18 12h.01" />
            </svg>
          </button>
          {menu && (
            <div role="menu" className="absolute right-0 top-8 z-10 w-40 overflow-hidden rounded-2xl bg-card py-1 shadow-[var(--shadow-lift)] ring-1 ring-line">
              <button type="button" role="menuitem" onClick={onNotToday} className="block w-full px-4 py-2 text-left text-sm hover:bg-soft">
                {t("popup.notToday")}
              </button>
              <button type="button" role="menuitem" onClick={onDelete} className="block w-full px-4 py-2 text-left text-sm text-danger hover:bg-soft">
                {t("popup.delete")}
              </button>
            </div>
          )}
        </div>
      </div>

      <h1 className="mt-1 line-clamp-2 break-words text-[24px] font-extrabold leading-tight">{task.title}</h1>
      <p className="mt-2 line-clamp-2 text-[15px] text-muted">{sub}</p>

      <div className="mt-6 flex items-center gap-2">
        <button
          type="button"
          onClick={onStarted}
          disabled={celebrating}
          className="flex-1 rounded-full bg-primary py-3 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
        >
          {t("popup.started")}
        </button>
        <button
          type="button"
          onClick={onDone}
          disabled={celebrating}
          className="flex flex-1 items-center justify-center gap-2 rounded-full bg-success py-3 font-semibold text-on-success transition-transform hover:scale-[1.02] active:scale-[0.98]"
        >
          <svg viewBox="0 0 24 24" width={18} height={18} fill="none" stroke="currentColor" strokeWidth={3} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <motion.path d="M5 12.5l4.5 4.5L19 7.5" initial={false} animate={{ pathLength: celebrating ? [0, 1] : 1 }} transition={{ duration: 0.3 }} />
          </svg>
          {t("popup.done")}
        </button>
      </div>

      {mode !== "snoozeChips" && !celebrating && (
        <button type="button" onClick={onSnoozeOpen} className="mx-auto mt-3 block rounded-full px-4 py-1.5 text-sm text-muted hover:text-ink">
          {t("popup.snooze")}
        </button>
      )}
      {children}
    </div>
  );
}
