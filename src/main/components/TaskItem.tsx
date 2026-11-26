import { motion } from "motion/react";
import { useTranslation } from "react-i18next";
import { taskComplete, taskDelete, taskReopen } from "../../shared/api";
import { formatRemaining } from "../../shared/format";
import type { Task } from "../../shared/types";
import DifficultyDot from "./DifficultyDot";
import Icon from "./Icon";

export default function TaskItem({ task }: { task: Task }) {
  const { t } = useTranslation();
  const done = task.status === "done";
  const due = task.dueAt && !done ? formatRemaining(task.dueAt, Math.floor(Date.now() / 1000)) : null;

  return (
    <motion.li
      layout
      initial={{ opacity: 0, y: -6 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, height: 0, marginTop: 0 }}
      transition={{ type: "spring", stiffness: 380, damping: 32 }}
      className="group flex items-center gap-4 rounded-2xl px-3 py-3 hover:bg-card"
    >
      <button
        type="button"
        role="checkbox"
        aria-checked={done}
        aria-label={task.title}
        onClick={() => void (done ? taskReopen(task.id) : taskComplete(task.id))}
        className={`grid h-6 w-6 shrink-0 place-items-center rounded-full border-2 transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary ${
          done ? "border-success bg-success" : "border-muted/50 hover:border-success"
        }`}
      >
        <svg viewBox="0 0 24 24" width={14} height={14} fill="none" stroke="var(--color-on-success)" strokeWidth={3.2} strokeLinecap="round" strokeLinejoin="round">
          <motion.path d="M5 12.5l4.5 4.5L19 7.5" initial={false} animate={{ pathLength: done ? 1 : 0, opacity: done ? 1 : 0 }} transition={{ duration: 0.3 }} />
        </svg>
      </button>
      <span className={`min-w-0 flex-1 truncate text-[16px] ${done ? "text-muted line-through decoration-muted/50" : ""}`}>{task.title}</span>
      {!done && <DifficultyDot value={task.difficulty} />}
      {due && (
        <span className={`shrink-0 text-sm tabular-nums ${due.overdue ? "font-medium text-danger" : "text-muted"}`}>
          {due.overdue ? t("today.overdue") : t("today.dueIn", { time: due.text })}
        </span>
      )}
      <button
        type="button"
        onClick={() => void taskDelete(task.id)}
        aria-label={t("today.delete")}
        className="grid h-8 w-8 shrink-0 place-items-center rounded-full text-muted opacity-0 transition-opacity hover:text-ink focus-visible:opacity-100 group-hover:opacity-100"
      >
        <Icon name="trash" size={18} />
      </button>
    </motion.li>
  );
}
