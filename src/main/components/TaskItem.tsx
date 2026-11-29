import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { listItem } from "../../shared/motion";
import { useTranslation } from "react-i18next";
import { focusStart, taskComplete, taskDelete, taskPick, taskReopen } from "../../shared/api";
import { formatRemaining } from "../../shared/format";
import type { Task } from "../../shared/types";
import { useApp } from "../store";
import DifficultyDot from "./DifficultyDot";
import Icon from "./Icon";
import TaskEditor from "./TaskEditor";

/** `on`: her zaman görünür ve renkli; değilse satırın üstüne gelince belirir. */
const rowBtn = (on = false) =>
  `grid h-8 w-8 shrink-0 place-items-center rounded-full transition-opacity focus-visible:outline-2 focus-visible:outline-primary ${
    on ? "text-primary" : "text-muted opacity-0 hover:text-ink focus-visible:opacity-100 group-hover:opacity-100"
  }`;

/** `picked`: bugünün en önemli işlerinden mi (sırası), `canPick`: seçilebilecek yer var mı. */
export default function TaskItem({ task, picked = false, canPick = true }: { task: Task; picked?: boolean; canPick?: boolean }) {
  const { t } = useTranslation();
  const focusing = useApp((s) => s.focus?.taskId === task.id);
  const [editing, setEditing] = useState(false);
  const done = task.status === "done";
  const due = task.dueAt && !done ? formatRemaining(task.dueAt, Math.floor(Date.now() / 1000)) : null;
  const sub = done ? "" : [task.firstStep && t("today.firstStep", { step: task.firstStep }), task.whenWhere].filter(Boolean).join(" · ");

  return (
    <motion.li layout initial={listItem.initial} animate={listItem.animate} exit={listItem.exit}>
      <div className="group flex items-center gap-4 rounded-2xl px-3 py-3 hover:bg-card">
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
        {done ? (
          <span className="min-w-0 flex-1 truncate text-[16px] text-muted line-through decoration-muted/50">{task.title}</span>
        ) : (
          <button
            type="button"
            aria-expanded={editing}
            title={t("today.edit.open")}
            onClick={() => setEditing(!editing)}
            className="min-w-0 flex-1 rounded-lg text-left focus-visible:outline-2 focus-visible:outline-primary"
          >
            <span className="block truncate text-[16px]">{task.title}</span>
            {sub && <span className="block truncate text-sm text-muted">{sub}</span>}
          </button>
        )}
        {!done && <DifficultyDot value={task.difficulty} />}
        {due && (
          <span className={`shrink-0 text-sm tabular-nums ${due.overdue ? "font-medium text-danger" : "text-muted"}`}>
            {due.overdue ? t("today.overdue") : t("today.dueIn", { time: due.text })}
          </span>
        )}
        <span className="-mr-1 flex shrink-0">
          {!done && (
            <>
              <button
                type="button"
                onClick={() => void focusStart(task.id)}
                disabled={focusing}
                aria-label={t(focusing ? "today.focusing" : "today.focus")}
                title={t(focusing ? "today.focusing" : "today.focus")}
                className={rowBtn(focusing)}
              >
                <Icon name="play" size={17} />
              </button>
              {(picked || canPick) && (
                <button
                  type="button"
                  aria-pressed={picked}
                  onClick={() => void taskPick(task.id, !picked).catch(() => undefined)}
                  aria-label={t(picked ? "today.unpick" : "today.pick")}
                  title={t(picked ? "today.unpick" : "today.pick")}
                  className={rowBtn(picked)}
                >
                  <Icon name="star" size={18} className={picked ? "fill-current" : ""} />
                </button>
              )}
            </>
          )}
          <button type="button" onClick={() => void taskDelete(task.id)} aria-label={t("today.delete")} className={rowBtn()}>
            <Icon name="trash" size={18} />
          </button>
        </span>
      </div>
      <AnimatePresence initial={false}>{editing && !done && <TaskEditor task={task} onClose={() => setEditing(false)} />}</AnimatePresence>
    </motion.li>
  );
}
