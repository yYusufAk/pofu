import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { devTriggerNow } from "../../shared/api";
import { awakeDayEnd, awakeDayKey } from "../../shared/due";
import { greetingKey } from "../../shared/format";
import type { Task } from "../../shared/types";
import Availability from "../components/Availability";
import DayStrip from "../components/DayStrip";
import Icon from "../components/Icon";
import QuickAdd from "../components/QuickAdd";
import Archive from "../components/Archive";
import TaskItem from "../components/TaskItem";
import { JustDoneBar } from "../components/TimeLog";
import { useApp } from "../store";

const MAX_PICKS = 3;

function Section({ title, tasks, picked = false, canPick = true }: { title: string; tasks: Task[]; picked?: boolean; canPick?: boolean }) {
  if (tasks.length === 0) return null;
  return (
    <section className="mt-8">
      <h2 className="mb-1 px-3 text-[15px] font-bold text-muted">{title}</h2>
      <ul>
        <AnimatePresence initial={false}>
          {tasks.map((t) => (
            <TaskItem key={t.id} task={t} picked={picked} canPick={canPick} />
          ))}
        </AnimatePresence>
      </ul>
    </section>
  );
}

export default function Today() {
  const { t } = useTranslation();
  const { tasks, daymap, profile } = useApp();
  const [showDone, setShowDone] = useState(false);
  const wakeMin = profile?.wakeMin ?? 7 * 60;
  const sleepMin = profile?.sleepMin ?? 23 * 60;
  const eod = awakeDayEnd(new Date(), wakeMin, sleepMin);

  const allOpen = tasks.filter((x) => x.status === "open");
  const done = tasks.filter((x) => x.status === "done").sort((a, b) => (b.completedAt ?? 0) - (a.completedAt ?? 0));
  // Günün en önemli işleri en üstte, kendi bölümünde durur.
  const todayKey = awakeDayKey(new Date(), wakeMin, sleepMin);
  const picks = allOpen.filter((x) => x.pickedDay === todayKey).sort((a, b) => (a.pickedRank ?? 9) - (b.pickedRank ?? 9));
  const canPick = picks.length < MAX_PICKS;
  const open = allOpen.filter((x) => x.pickedDay !== todayKey);
  const today = open.filter((x) => x.dueAt !== null && x.dueAt <= eod);
  const soon = open.filter((x) => x.dueAt !== null && x.dueAt > eod);
  const someday = open.filter((x) => x.dueAt === null);
  const date = new Date().toLocaleDateString("tr-TR", { weekday: "long", day: "numeric", month: "long" });

  return (
    <div className="mx-auto max-w-[680px] px-8 pb-28 pt-8">
      <header className="flex items-end justify-between">
        <div className="flex items-center gap-4">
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
      <Availability />
      <QuickAdd wakeMin={wakeMin} sleepMin={sleepMin} />

      {allOpen.length === 0 && done.length === 0 && (
        <div className="mt-12 flex flex-col items-center gap-3 text-center text-muted">
          <p>{t("today.empty")}</p>
        </div>
      )}

      <JustDoneBar />
      <Section title={t("today.sections.picks")} tasks={picks} picked />
      <Section title={t("today.sections.today")} tasks={today} canPick={canPick} />
      <Section title={t("today.sections.soon")} tasks={soon} canPick={canPick} />
      <Section title={t("today.sections.someday")} tasks={someday} canPick={canPick} />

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
            {t("today.doneWeek", { count: done.length })}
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
      <Archive />
    </div>
  );
}
