import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { onTasksChanged, tasksArchive } from "../../shared/api";
import { soft } from "../../shared/motion";
import type { Task } from "../../shared/types";
import { useApp } from "../store";
import Icon from "./Icon";
import TaskItem from "./TaskItem";

const PAGE = 40;

/** Bu haftadan önce bitenler: göz önünde değil, istenince açılır; aya göre gruplu, sayfa sayfa. */
export default function Archive() {
  const { t } = useTranslation();
  const tasks = useApp((s) => s.tasks);
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<Task[]>([]);
  const [more, setMore] = useState(false);
  const [query, setQuery] = useState("");
  // Bu haftanın en eski biteni ya da şimdi: arşiv bundan öncesidir.
  const weekDone = tasks.filter((x) => x.status === "done" && x.completedAt);
  const before = weekDone.length ? Math.min(...weekDone.map((x) => x.completedAt ?? 0)) : Math.floor(Date.now() / 1000);

  const load = useCallback(
    async (from: number, append: boolean) => {
      const page = await tasksArchive(from, PAGE).catch(() => [] as Task[]);
      setItems((cur) => (append ? [...cur, ...page] : page));
      setMore(page.length === PAGE);
    },
    [],
  );

  useEffect(() => {
    if (!open) return;
    void load(before, false);
    const un = onTasksChanged(() => void load(before, false));
    return () => void un.then((f) => f());
  }, [open, before, load]);

  const q = query.trim().toLocaleLowerCase("tr");
  const shown = q ? items.filter((x) => x.title.toLocaleLowerCase("tr").includes(q)) : items;
  const groups: [string, Task[]][] = [];
  for (const x of shown) {
    const label = new Date((x.completedAt ?? 0) * 1000).toLocaleDateString("tr-TR", { month: "long", year: "numeric" });
    const g = groups.find(([l]) => l === label);
    if (g) g[1].push(x);
    else groups.push([label, [x]]);
  }

  return (
    <section className="mt-4">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex items-center gap-1 px-3 text-[15px] font-bold text-muted hover:text-ink">
        <motion.span animate={{ rotate: open ? 90 : 0 }} className="inline-flex">
          <Icon name="chevron" size={16} />
        </motion.span>
        {open ? t("today.archive.hide") : t("today.archive.show")}
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={soft(0.24)} className="overflow-hidden">
            {items.length === 0 ? (
              <p className="px-3 py-3 text-sm text-muted">{t("today.archive.empty")}</p>
            ) : (
              <>
                <input
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t("today.archive.search")}
                  aria-label={t("today.archive.search")}
                  className="mx-3 mt-3 w-[calc(100%-1.5rem)] rounded-2xl bg-card px-4 py-2 text-[15px] shadow-[var(--shadow-soft)] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
                />
                {groups.map(([label, list]) => (
                  <div key={label} className="mt-3">
                    <h3 className="px-3 text-sm font-semibold text-muted first-letter:uppercase">{label}</h3>
                    <ul>
                      {list.map((x) => (
                        <TaskItem key={x.id} task={x} />
                      ))}
                    </ul>
                  </div>
                ))}
                {more && !q && (
                  <button type="button" onClick={() => void load(items[items.length - 1].completedAt ?? 0, true)} className="mx-3 mt-2 rounded-full px-4 py-1.5 text-sm text-primary hover:bg-card">
                    {t("today.archive.more")}
                  </button>
                )}
              </>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </section>
  );
}
