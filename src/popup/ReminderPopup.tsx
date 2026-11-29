import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { describeRule } from "../shared/rules";
import type { Reminder, ReminderAction } from "../shared/types";
import { enterStartsTask } from "./keys";

interface Props {
  reminder: Reminder;
  celebrating: boolean;
  onAction: (a: ReminderAction) => void;
}

export default function ReminderPopup({ reminder, celebrating, onAction }: Props) {
  const { t } = useTranslation();

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onAction("snooze5");
      if (enterStartsTask(e.key, e.target)) onAction("done");
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onAction]);

  return (
    <div>
      <div className="flex items-center gap-3">
        <span className="grid h-10 w-10 place-items-center rounded-2xl bg-soft text-primary" aria-hidden="true">
          <svg width={20} height={20} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round">
            <path d="M18 9a6 6 0 1 0-12 0c0 6-2.5 7.5-2.5 7.5h17S18 15 18 9ZM10 19.5a2 2 0 0 0 4 0" />
          </svg>
        </span>
        <p className="font-display text-[15px] font-bold text-primary-strong">{celebrating ? t("popup.great") : t("reminderPopup.kicker")}</p>
      </div>

      <h1 className="mt-3 line-clamp-2 break-words text-[24px] font-extrabold leading-tight">{reminder.title}</h1>
      <p className="mt-1 line-clamp-2 text-[15px] text-muted">{describeRule(reminder.rule)}</p>

      <button
        type="button"
        onClick={() => onAction("done")}
        disabled={celebrating}
        className="mt-6 flex w-full items-center justify-center gap-2 rounded-full bg-success py-3 font-semibold text-on-success transition-transform hover:scale-[1.02] active:scale-[0.98]"
      >
        <svg viewBox="0 0 24 24" width={18} height={18} fill="none" stroke="currentColor" strokeWidth={3} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M5 12.5l4.5 4.5L19 7.5" />
        </svg>
        {t("reminderPopup.done")}
      </button>
      <div className="mt-2 flex gap-2">
        <button type="button" disabled={celebrating} onClick={() => onAction("snooze5")} className="flex-1 rounded-full bg-soft py-2.5 text-sm font-medium hover:bg-line">
          {t("reminderPopup.snooze5")}
        </button>
        <button type="button" disabled={celebrating} onClick={() => onAction("snooze10")} className="flex-1 rounded-full bg-soft py-2.5 text-sm font-medium hover:bg-line">
          {t("reminderPopup.snooze10")}
        </button>
      </div>
      {/* Tek seferlik hatırlatıcının "yarını" yok. */}
      {reminder.rule.type !== "once" && (
        <button type="button" disabled={celebrating} onClick={() => onAction("skipToday")} className="mx-auto mt-3 block rounded-full px-4 py-1.5 text-sm text-muted hover:text-ink">
          {t("reminderPopup.skipToday")}
        </button>
      )}
    </div>
  );
}
