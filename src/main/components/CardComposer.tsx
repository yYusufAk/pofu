import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { cardCreate, cardsCreateMany } from "../../shared/api";
import { parseBulk, summarize } from "../../shared/bulk";

type Tab = "single" | "bulk" | "import";

const field =
  "w-full rounded-2xl bg-soft px-4 py-3 text-[16px] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary";

export default function CardComposer({
  decks,
  defaultDeck,
  importPanel,
}: {
  decks: string[];
  defaultDeck: string;
  importPanel?: (deck: string) => React.ReactNode;
}) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<Tab>("single");
  const [deck, setDeck] = useState(defaultDeck);
  // Üstte başka bir kategori seçilince yeni kartlar oraya gider.
  useEffect(() => setDeck(defaultDeck), [defaultDeck]);
  const [front, setFront] = useState("");
  const [back, setBack] = useState("");
  const [reverse, setReverse] = useState(false);
  const [bulk, setBulk] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const parsed = useMemo(() => parseBulk(bulk), [bulk]);
  const sum = summarize(parsed);

  async function addSingle() {
    if (!front.trim() || busy) return;
    setBusy(true);
    try {
      const hasBack = back.trim().length > 0;
      const made = await cardCreate({ kind: hasBack ? "qa" : "exposure", front, back: hasBack ? back : null, reverse: hasBack && reverse, deck });
      setFront("");
      setBack("");
      setNote(t("memory.added", { count: made.length }));
    } finally {
      setBusy(false);
    }
  }

  async function addBulk() {
    if (parsed.length === 0 || busy) return;
    setBusy(true);
    try {
      const n = await cardsCreateMany(
        parsed.map((c) => (c.kind === "qa" ? { kind: "qa", front: c.front, back: c.back, reverse, deck } : { kind: "exposure", front: c.front, back: null, reverse: false, deck })),
      );
      setBulk("");
      setNote(t("memory.added", { count: n }));
    } finally {
      setBusy(false);
    }
  }

  const tabs: Tab[] = ["single", "bulk", "import"];
  const options = decks.includes(deck) ? decks : [...decks, deck];
  const deckPicker = (
    <label className="flex items-center gap-2 text-sm text-muted">
      {t("memory.decks.addTo")}
      <select
        value={deck}
        onChange={(e) => setDeck(e.target.value)}
        className="rounded-xl bg-soft px-3 py-1.5 text-sm text-ink outline-none focus-visible:ring-2 focus-visible:ring-primary"
      >
        {options.map((d) => (
          <option key={d} value={d}>
            {d}
          </option>
        ))}
      </select>
    </label>
  );

  return (
    <section className="rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]">
      <div role="tablist" aria-label={t("memory.title")} className="flex gap-1 rounded-2xl bg-soft p-1">
        {tabs.map((k) => (
          <button
            key={k}
            type="button"
            role="tab"
            aria-selected={tab === k}
            onClick={() => {
              setTab(k);
              setNote(null);
            }}
            className={`flex-1 rounded-xl px-3 py-1.5 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
              tab === k ? "bg-card font-semibold text-ink shadow-[var(--shadow-soft)]" : "text-muted hover:text-ink"
            }`}
          >
            {t(`memory.tabs.${k}`)}
          </button>
        ))}
      </div>

      {tab === "single" && (
        <form
          className="mt-4 space-y-3"
          onSubmit={(e) => {
            e.preventDefault();
            void addSingle();
          }}
        >
          <input value={front} maxLength={500} onChange={(e) => setFront(e.target.value)} placeholder={t("memory.frontPlaceholder")} aria-label={t("memory.front")} className={field} />
          <input value={back} maxLength={500} onChange={(e) => setBack(e.target.value)} placeholder={t("memory.backPlaceholder")} aria-label={t("memory.back")} className={field} />
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-4">
              {deckPicker}
              <label className={`flex items-center gap-2 text-sm ${back.trim() ? "text-ink" : "text-muted/60"}`}>
                <input type="checkbox" disabled={!back.trim()} checked={reverse} onChange={(e) => setReverse(e.target.checked)} className="h-4 w-4 accent-[var(--color-primary)]" />
                {t("memory.reverse")}
              </label>
            </div>
            <button type="submit" disabled={!front.trim() || busy} className="rounded-full bg-primary px-6 py-2.5 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40">
              {t("memory.add")}
            </button>
          </div>
        </form>
      )}

      {tab === "bulk" && (
        <div className="mt-4 space-y-3">
          <textarea
            value={bulk}
            onChange={(e) => setBulk(e.target.value)}
            rows={6}
            placeholder={t("memory.bulkPlaceholder")}
            aria-label={t("memory.tabs.bulk")}
            className={`${field} resize-y font-[inherit] leading-relaxed`}
          />
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="text-sm text-muted" aria-live="polite">
              {parsed.length > 0 ? t("memory.bulkSummary", sum) : ""}
            </p>
            <div className="flex flex-wrap items-center gap-4">
              {deckPicker}
              <label className="flex items-center gap-2 text-sm">
                <input type="checkbox" checked={reverse} onChange={(e) => setReverse(e.target.checked)} className="h-4 w-4 accent-[var(--color-primary)]" />
                {t("memory.reverse")}
              </label>
              <button
                type="button"
                onClick={() => void addBulk()}
                disabled={parsed.length === 0 || busy}
                className="rounded-full bg-primary px-6 py-2.5 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
              >
                {t("memory.bulkAdd")}
              </button>
            </div>
          </div>
        </div>
      )}

      {tab === "import" && (
        <div className="mt-4">
          {importPanel ? (
            <>
              <div className="mb-4">{deckPicker}</div>
              {importPanel(deck)}
            </>
          ) : (
            <p className="text-sm text-muted">{t("memory.importSoon")}</p>
          )}
        </div>
      )}

      {note && (
        <p role="status" className="mt-3 text-sm font-medium text-success">
          {note}
        </p>
      )}
    </section>
  );
}
