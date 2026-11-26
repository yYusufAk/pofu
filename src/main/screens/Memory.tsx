import { AnimatePresence } from "motion/react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { cardsCounts, cardsList, onCardsChanged, reviewStartNow } from "../../shared/api";
import type { Card, DeckCounts } from "../../shared/types";
import CardComposer from "../components/CardComposer";
import CardItem from "../components/CardItem";
import ImportPanel from "../components/ImportPanel";

export default function Memory() {
  const { t } = useTranslation();
  const [cards, setCards] = useState<Card[]>([]);
  const [counts, setCounts] = useState<DeckCounts>({ due: 0, newAvailable: 0, total: 0 });
  const [query, setQuery] = useState("");

  const refresh = useCallback(async () => {
    const [list, k] = await Promise.all([cardsList(query), cardsCounts()]);
    setCards(list);
    setCounts(k);
  }, [query]);

  useEffect(() => {
    void refresh();
    const un = onCardsChanged(() => void refresh());
    const tick = setInterval(() => void refresh(), 60_000);
    return () => {
      void un.then((f) => f());
      clearInterval(tick);
    };
  }, [refresh]);

  const ready = counts.due + counts.newAvailable;

  return (
    <div className="mx-auto max-w-[720px] px-8 pb-16 pt-12">
      <header>
        <h1 className="text-[30px] font-extrabold leading-tight">{t("memory.title")}</h1>
        <p className="mt-1 text-muted">{t("memory.subtitle")}</p>
      </header>

      <section className="mt-8 flex items-center justify-between gap-6 rounded-[var(--radius-card)] bg-primary px-6 py-5 text-on-primary shadow-[var(--shadow-lift)]">
        <div>
          <p className="font-display text-[28px] font-extrabold leading-tight">{ready > 0 ? t("memory.todayCount", { count: ready }) : t("memory.todayNone")}</p>
          <p className="mt-1 text-sm opacity-85">
            {t("memory.dueNew", { due: counts.due, fresh: counts.newAvailable })} — {t("memory.total", { count: counts.total })}
          </p>
        </div>
        <button
          type="button"
          disabled={ready === 0}
          onClick={() => void reviewStartNow().catch(() => undefined)}
          className="shrink-0 rounded-full bg-sun px-6 py-3 font-semibold text-ink transition-transform hover:scale-[1.03] active:scale-[0.98] disabled:opacity-50"
        >
          {t("memory.studyNow")}
        </button>
      </section>

      <div className="mt-6">
        <CardComposer importPanel={<ImportPanel />} />
      </div>

      <div className="mt-8">
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t("memory.search")}
          aria-label={t("memory.search")}
          className="w-full rounded-2xl bg-card px-4 py-2.5 text-[15px] shadow-[var(--shadow-soft)] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
        />
        {cards.length === 0 ? (
          <p className="mt-12 text-center text-muted">{t("memory.empty")}</p>
        ) : (
          <ul className="mt-3">
            <AnimatePresence initial={false}>
              {cards.map((c) => (
                <CardItem key={c.id} card={c} />
              ))}
            </AnimatePresence>
          </ul>
        )}
      </div>
    </div>
  );
}
