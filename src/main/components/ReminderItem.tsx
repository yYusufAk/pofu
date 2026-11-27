import { motion } from "motion/react";
import { listItem } from "../../shared/motion";
import { useTranslation } from "react-i18next";
import { reminderDelete, reminderSetPaused } from "../../shared/api";
import { describeRule, formatNext } from "../../shared/rules";
import type { Reminder } from "../../shared/types";
import Icon from "./Icon";

export default function ReminderItem({ reminder }: { reminder: Reminder }) {
  const { t } = useTranslation();
  const r = reminder;
  const finished = r.rule.type === "once" && !r.nextFireAt && !r.snoozedUntil;
  const when = r.snoozedUntil && (!r.nextFireAt || r.snoozedUntil < r.nextFireAt) ? r.snoozedUntil : r.nextFireAt;

  return (
    <motion.li
      layout
      initial={listItem.initial}
      animate={listItem.animate}
      exit={listItem.exit}
      className={`group flex items-center gap-4 rounded-2xl px-3 py-3 hover:bg-card ${r.paused || finished ? "opacity-60" : ""}`}
    >
      <span className="grid h-10 w-10 shrink-0 place-items-center rounded-2xl bg-soft text-primary" aria-hidden="true">
        <Icon name="reminders" size={20} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[16px] font-medium">{r.title}</span>
        <span className="block truncate text-sm text-muted">{describeRule(r.rule)}</span>
      </span>
      <span className="shrink-0 text-right text-sm tabular-nums text-muted">
        {finished ? t("reminders.finished") : r.paused ? t("reminders.paused") : when ? t("reminders.next", { when: formatNext(when, new Date()) }) : ""}
      </span>
      {!finished && (
        <button
          type="button"
          role="switch"
          aria-checked={!r.paused}
          aria-label={r.paused ? t("reminders.resume") : t("reminders.pause")}
          title={r.paused ? t("reminders.resume") : t("reminders.pause")}
          onClick={() => void reminderSetPaused(r.id, !r.paused)}
          className={`relative h-6 w-10 shrink-0 rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary ${
            r.paused ? "bg-line" : "bg-primary"
          }`}
        >
          <motion.span
            className="absolute top-0.5 h-5 w-5 rounded-full bg-card shadow"
            animate={{ left: r.paused ? 2 : 18 }}
            transition={{ type: "spring", stiffness: 500, damping: 32 }}
          />
        </button>
      )}
      <button
        type="button"
        onClick={() => void reminderDelete(r.id)}
        aria-label={t("reminders.delete")}
        className="grid h-8 w-8 shrink-0 place-items-center rounded-full text-muted opacity-0 transition-opacity hover:text-danger focus-visible:opacity-100 group-hover:opacity-100"
      >
        <Icon name="trash" size={18} />
      </button>
    </motion.li>
  );
}
