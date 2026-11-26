import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { devTriggerNow } from "../../shared/api";
import { awakeDayEnd } from "../../shared/due";
import { greetingKey } from "../../shared/format";
import Pofu from "../../shared/Pofu";
import type { Task } from "../../shared/types";
import DayStrip from "../components/DayStrip";
import Icon from "../components/Icon";
import QuickAdd from "../components/QuickAdd";
import TaskItem from "../components/TaskItem";
import { useApp } from "../store";

function Section({ title, tasks }: { title: string; tasks: Task[] }) {
  if (tasks.length === 0) return null;
  return (
    <section className="mt-8">
      <h2 className="mb-1 px-3 text-[15px] font-bold text-muted">{title}</h2>
      <ul>
        <AnimatePresence initial={false}>
          {tasks.map((t) => (
            <TaskItem key={t.id} task={t} />
          ))}
        </AnimatePresence>
      </ul>
    </section>
  );
}

export default function Today() {
  const { t } = useTranslation();
  const { tasks, daymap, profile, settings } = useApp();
  const mascot = settings?.mascotEnabled ?? true;
  const [showDone, setShowDone] = useState(false);
  const wakeMin = profile?.wakeMin ?? 7 * 60;
  const sleepMin = profile?.sleepMin ?? 23 * 60;
  const eod = awakeDayEnd(new Date(), wakeMin, sleepMin);

  const open = tasks.filter((x) => x.status === "open");
  const done = tasks.filter((x) => x.status === "done");
  const today = open.filter((x) => x.dueAt !== null && x.dueAt <= eod);
  const soon = open.filter((x) => x.dueAt !== null && x.dueAt > eod);
  const someday = open.filter((x) => x.dueAt === null);
  const date = new Date().toLocaleDateString("tr-TR", { weekday: "long", day: "numeric", month: "long" });

  return (
    <div className="mx-auto max-w-[680px] px-8 pb-16 pt-12">
      <header className="flex items-end justify-between">
        <div className="flex items-center gap-4">
          {mascot && <Pofu mood="idle" size={64} />}
          <div>
          <h1 className="text-[30px] font-extrabold leading-tight">{t(`today.greeting.${greetingKey(new Date())}`)}</h1>
          <p className="mt-1 text-muted first-letter:uppercase">{date}</p>
          </div>
        </div>
        {import.meta.env.DEV && (
          <button type="button" onClick={() => void devTriggerNow()} className="rounded-full px-3 py-1.5 text-xs text-muted ring-1 ring-line hover:text-ink">
            {t("today.devTrigger")}
          </button>
        )}
      </header>

      {daymap && <DayStrip map={daymap} />}
      <QuickAdd wakeMin={wakeMin} sleepMin={sleepMin} />

      {open.length === 0 && done.length === 0 && (
        <div className="mt-12 flex flex-col items-center gap-3 text-center text-muted">
          {mascot && <Pofu mood="sleepy" size={88} />}
          <p>{t("today.empty")}</p>
        </div>
      )}

      <Section title={t("today.sections.today")} tasks={today} />
      <Section title={t("today.sections.soon")} tasks={soon} />
      <Section title={t("today.sections.someday")} tasks={someday} />

      {done.length > 0 && (
        <section className="mt-8">
          <button
            type="button"
            aria-expanded={showDone}
            onClick={() => setShowDone(!showDone)}
            className="flex items-center gap-1 px-3 text-[15px] font-bold text-muted hover:text-ink"
          >
            <motion.span animate={{ rotate: showDone ? 90 : 0 }} className="inline-flex">
              <Icon name="chevron" size={16} />
            </motion.span>
            {t("today.doneCount", { count: done.length })}
          </button>
          {showDone && (
            <ul>
              <AnimatePresence initial={false}>
                {done.map((x) => (
                  <TaskItem key={x.id} task={x} />
                ))}
              </AnimatePresence>
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
