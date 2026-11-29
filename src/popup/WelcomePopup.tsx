import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { popupReminderAction } from "../shared/api";
import { formatPast } from "../shared/format";
import type { ReminderAction, Task, WaitingReminder } from "../shared/types";

interface Props {
  reminders: WaitingReminder[];
  task: Task | null;
  cards: number;
  onClose: () => void;
  onStart: (taskId: string) => void;
  onStudy: () => void;
}

const small = "shrink-0 rounded-full px-3 py-1.5 text-sm font-medium transition-colors disabled:opacity-40";

/** Dönüşte: uzaktayken birikenler tek kartta. */
export default function WelcomePopup({ reminders, task, cards, onClose, onStart, onStudy }: Props) {
  const { t } = useTranslation();
  const [handled, setHandled] = useState<Record<string, ReminderAction>>({});
  const now = new Date();
  const open = reminders.filter((r) => !handled[r.nudgeId]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);

  async function act(list: WaitingReminder[], a: ReminderAction) {
    for (const r of list) {
      try {
        await popupReminderAction(r.reminder.id, a, r.nudgeId);
      } catch {
        // hatırlatıcı bu arada silinmiş olabilir: satır yine de kapanır
      }
      setHandled((h) => ({ ...h, [r.nudgeId]: a }));
    }
  }

  return (
    <div>
      <p className="font-display text-[15px] font-bold text-primary-strong">{t("welcome.kicker")}</p>
      <h1 className="mt-1 text-[24px] font-extrabold leading-tight">{t("welcome.title")}</h1>
      <ul className="mt-3 max-h-[228px] space-y-1 overflow-y-auto pr-1">
        {reminders.map((r) => {
          const a = handled[r.nudgeId];
          return (
            <li key={r.nudgeId} className={`flex items-center gap-2 rounded-2xl px-3 py-2 transition-opacity ${a ? "opacity-50" : "bg-soft/70"}`}>
              <span className="min-w-0 flex-1">
                <span className={`block truncate text-[15px] ${a === "done" ? "line-through decoration-muted/60" : ""}`}>{r.reminder.title}</span>
                <span className="block text-xs text-muted tabular-nums">{formatPast(r.fireAt, now)}</span>
              </span>
              {a ? (
                <span className="text-sm text-muted">{t(a === "done" ? "welcome.done" : "welcome.later")}</span>
              ) : (
                <>
                  <button type="button" onClick={() => void act([r], "snooze10")} className={`${small} text-muted hover:text-ink`}>
                    {t("reminderPopup.snooze10")}
                  </button>
                  <button type="button" onClick={() => void act([r], "done")} className={`${small} bg-success text-on-success`}>
                    {t("reminderPopup.done")}
                  </button>
                </>
              )}
            </li>
          );
        })}
      </ul>
      {open.length > 1 && (
        <button type="button" onClick={() => void act(open, "done")} className="mt-2 w-full rounded-full bg-soft py-2 text-sm font-medium hover:bg-line">
          {t("welcome.allDone")}
        </button>
      )}
      {(task || cards > 0) && (
        <div className="mt-4 space-y-2 border-t border-line pt-4">
          {task && (
            <div className="flex items-center gap-3">
              <span className="min-w-0 flex-1">
                <span className="block text-xs text-muted">{t("welcome.task")}</span>
                <span className="block truncate text-[15px] font-medium">{task.title}</span>
              </span>
              <button type="button" onClick={() => onStart(task.id)} className={`${small} bg-primary text-on-primary`}>
                {t("popup.started")}
              </button>
            </div>
          )}
          {cards > 0 && (
            <div className="flex items-center gap-3">
              <span className="min-w-0 flex-1 text-[15px]">{t("welcome.cards", { count: cards })}</span>
              <button type="button" onClick={onStudy} className={`${small} bg-soft hover:bg-line`}>
                {t("welcome.study")}
              </button>
            </div>
          )}
        </div>
      )}
      <button type="button" onClick={onClose} className="mx-auto mt-4 block rounded-full px-5 py-2 text-sm text-muted hover:text-ink">
        {t("welcome.close")}
      </button>
    </div>
  );
}
