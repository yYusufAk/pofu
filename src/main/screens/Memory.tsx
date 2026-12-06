import { AnimatePresence } from "motion/react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  cardsCounts,
  cardsList,
  decksList,
  onCardsChanged,
  reviewStartNow,
} from "../../shared/api";
import { type CardSort, sortCards } from "../../shared/recall";
import type { Card, CardKind, Deck, DeckCounts } from "../../shared/types";
import CardComposer from "../components/CardComposer";
import CardItem from "../components/CardItem";
import DeckBar from "../components/DeckBar";
import { parseDay } from "../components/DeckExam";
import ImportPanel from "../components/ImportPanel";

// Anahtarlar eski adla ("hadi") kaldı: değişirse kayıtlı seçim kaybolur.
const DECK_KEY = "hadi.memory.deck";

function readDeck(): string | null {
  try {
    return localStorage.getItem(DECK_KEY);
  } catch {
    return null;
  }
}

const SORT_KEY = "hadi.memory.sort";

function readSort(): CardSort {
  try {
    return localStorage.getItem(SORT_KEY) === "newest" ? "newest" : "recall";
  } catch {
    return "recall";
  }
}

export default function Memory() {
  const { t } = useTranslation();
  const [cards, setCards] = useState<Card[]>([]);
  const [counts, setCounts] = useState<DeckCounts>({
    due: 0,
    newAvailable: 0,
    total: 0,
  });
  const [query, setQuery] = useState("");
  // Soru-cevap kartları ve hatırlatma kartları ayrı listelerde durur.
  const [kind, setKind] = useState<CardKind>("qa");
  // Varsayılan: unutma eğrisi (unutulma riski en yüksek önce).
  const [sort, setSort] = useState<CardSort>(readSort);
  const [decks, setDecks] = useState<Deck[]>([]);
  const [deck, setDeckState] = useState<string | null>(readDeck);

  const setDeck = useCallback((d: string | null) => {
    setDeckState(d);
    try {
      if (d) localStorage.setItem(DECK_KEY, d);
      else localStorage.removeItem(DECK_KEY);
    } catch {
      /* tarayıcı depolaması yoksa sadece bu oturumda hatırlanır */
    }
  }, []);

  const refresh = useCallback(async () => {
    const [list, k, ds] = await Promise.all([
      cardsList(query),
      cardsCounts(deck),
      decksList(),
    ]);
    setCards(list);
    setCounts(k);
    setDecks(ds);
    // Seçili kategori silindiyse "Tümü"ne dön. Güncel seçime bakılır: yeniden adlandırmada
    // yenileme yeni ad seçilmeden önce başlamış olabilir.
    setDeckState((cur) => {
      if (!cur || ds.some((d) => d.name === cur)) return cur;
      try {
        localStorage.removeItem(DECK_KEY);
      } catch {
        /* yok say */
      }
      return null;
    });
  }, [query, deck]);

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
  const names = decks.map((d) => d.name);
  const inDeck = deck ? cards.filter((c) => c.deck === deck) : cards;
  const shown = sortCards(
    inDeck.filter((c) => c.kind === kind),
    sort,
    Date.now() / 1000,
  );

  function changeSort(s: CardSort) {
    setSort(s);
    try {
      localStorage.setItem(SORT_KEY, s);
    } catch {
      /* sadece bu oturumda hatırlanır */
    }
  }
  const kindCount = (k: CardKind) => inDeck.filter((c) => c.kind === k).length;
  const allTotal = decks.reduce((n, d) => n + d.total, 0);
  const exam = decks.find((d) => d.name === deck)?.exam ?? null;
  // "Tümü" görünümünde en yakın sınav hatırlatılır.
  const nextExam =
    deck === null
      ? (decks
          .filter((d) => d.exam && d.total > 0)
          .sort(
            (a, b) => (a.exam?.daysLeft ?? 0) - (b.exam?.daysLeft ?? 0),
          )[0] ?? null)
      : null;

  return (
    <div className="mx-auto max-w-[720px] px-8 pb-16 pt-8">
      <header>
        <h1 className="text-[30px] font-extrabold leading-tight">
          {t("memory.title")}
        </h1>
        <p className="mt-1 text-muted">{t("memory.subtitle")}</p>
      </header>

      <div className="mt-6">
        <DeckBar
          decks={decks}
          total={allTotal}
          selected={deck}
          onSelect={setDeck}
        />
      </div>

      <section className="mt-5 flex items-center justify-between gap-6 rounded-[var(--radius-card)] bg-primary px-6 py-5 text-on-primary shadow-[var(--shadow-lift)]">
        <div>
          {deck && (
            <p className="text-sm font-semibold uppercase tracking-wide opacity-80">
              {deck}
            </p>
          )}
          <p className="font-display text-[28px] font-extrabold leading-tight">
            {ready > 0
              ? t("memory.todayCount", { count: ready })
              : t("memory.todayNone")}
          </p>
          <p className="mt-1 text-sm opacity-85">
            {t("memory.dueNew", {
              due: counts.due,
              fresh: counts.newAvailable,
            })}{" "}
            · {t("memory.total", { count: counts.total })}
          </p>
          {exam && counts.total > 0 && (
            <p className="mt-1 text-sm opacity-85">
              {t("memory.exam.ready", {
                pct: Math.round(exam.readiness * 100),
              })}
              {exam.newLeft > 0 &&
                ` · ${t("memory.exam.pace", { count: exam.newLeft })}`}
            </p>
          )}
          {nextExam?.exam && nextExam.examDay && (
            <p className="mt-1 text-sm opacity-85">
              {t("memory.exam.next", {
                deck: nextExam.name,
                date: parseDay(nextExam.examDay).toLocaleDateString("tr-TR", {
                  day: "numeric",
                  month: "long",
                }),
                pct: Math.round(nextExam.exam.readiness * 100),
              })}
            </p>
          )}
        </div>
        <div className="flex shrink-0 flex-col items-stretch gap-2">
          <button
            type="button"
            disabled={ready === 0}
            onClick={() => void reviewStartNow(deck).catch(() => undefined)}
            className="shrink-0 rounded-full bg-sun px-6 py-3 font-semibold text-ink transition-transform hover:scale-[1.03] active:scale-[0.98] disabled:opacity-50"
          >
            {t("memory.studyNow")}
          </button>
          {kindCount("qa") > 0 && (
            <button
              type="button"
              title={t("memory.practiceHint")}
              onClick={() =>
                void reviewStartNow(deck, true).catch(() => undefined)
              }
              className="rounded-full px-5 py-2 text-sm font-semibold text-on-primary ring-1 ring-on-primary/50 transition-transform hover:scale-[1.03] hover:bg-on-primary/10 active:scale-[0.98]"
            >
              {t("memory.practice")}
            </button>
          )}
        </div>
      </section>

      <div className="mt-6">
        <CardComposer
          decks={names}
          defaultDeck={deck ?? "Genel"}
          importPanel={(d) => <ImportPanel deck={d} />}
        />
      </div>

      <div className="mt-8">
        <div
          role="tablist"
          aria-label={t("memory.title")}
          className="mb-3 flex gap-1 rounded-2xl bg-soft p-1"
        >
          {(["qa", "exposure"] as CardKind[]).map((k) => (
            <button
              key={k}
              type="button"
              role="tab"
              aria-selected={kind === k}
              onClick={() => setKind(k)}
              className={`flex flex-1 items-center justify-center gap-2 rounded-xl px-3 py-1.5 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
                kind === k
                  ? "bg-card font-semibold text-ink shadow-[var(--shadow-soft)]"
                  : "text-muted hover:text-ink"
              }`}
            >
              {t(`memory.listKinds.${k}`)}
              <span className="tabular-nums opacity-70">{kindCount(k)}</span>
            </button>
          ))}
        </div>
        <div className="flex gap-2">
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("memory.search")}
            aria-label={t("memory.search")}
            className="min-w-0 flex-1 rounded-2xl bg-card px-4 py-2.5 text-[15px] shadow-[var(--shadow-soft)] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
          />
          <select
            value={sort}
            onChange={(e) => changeSort(e.target.value as CardSort)}
            aria-label={t("memory.sort.label")}
            className="shrink-0 cursor-pointer rounded-2xl bg-card px-4 py-2.5 text-sm text-muted shadow-[var(--shadow-soft)] outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            <option value="recall">{t("memory.sort.recall")}</option>
            <option value="newest">{t("memory.sort.newest")}</option>
          </select>
        </div>
        {shown.length === 0 ? (
          <p className="mt-12 text-center text-muted">
            {cards.length === 0
              ? t("memory.empty")
              : inDeck.length === 0
                ? t("memory.decks.empty")
                : t(`memory.listEmpty.${kind}`)}
          </p>
        ) : (
          <ul className="mt-3">
            <AnimatePresence initial={false}>
              {shown.map((c) => (
                <CardItem
                  key={c.id}
                  card={c}
                  decks={names}
                  showDeck={deck === null}
                />
              ))}
            </AnimatePresence>
          </ul>
        )}
      </div>
    </div>
  );
}
