import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { deckCreate, deckDelete, deckRename } from "../../shared/api";
import { soft } from "../../shared/motion";
import type { Deck } from "../../shared/types";
import DeckExam from "./DeckExam";

const DEFAULT_DECK = "Genel";

const chip = (on: boolean) =>
  `flex h-9 items-center gap-2 rounded-full px-4 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
    on ? "bg-primary font-semibold text-on-primary" : "bg-card text-muted shadow-[var(--shadow-soft)] hover:text-ink"
  }`;

const input =
  "h-9 w-44 rounded-full bg-card px-4 text-sm shadow-[var(--shadow-soft)] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary";

type Mode = { kind: "idle" } | { kind: "add" } | { kind: "rename" } | { kind: "confirmDelete" };

/** Ezber kategorileri: süzme çipleri + ekleme, yeniden adlandırma ve silme. */
export default function DeckBar({
  decks,
  total,
  selected,
  onSelect,
}: {
  decks: Deck[];
  total: number;
  selected: string | null;
  onSelect: (deck: string | null) => void;
}) {
  const { t } = useTranslation();
  const [mode, setMode] = useState<Mode>({ kind: "idle" });
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  function open(next: Mode, initial = "") {
    setMode(next);
    setName(initial);
    setError(null);
  }

  async function submit() {
    if (!name.trim()) return;
    try {
      if (mode.kind === "add") onSelect(await deckCreate(name));
      else if (mode.kind === "rename" && selected) onSelect(await deckRename(selected, name));
      open({ kind: "idle" });
    } catch {
      setError(t("memory.decks.exists"));
    }
  }

  async function remove() {
    if (!selected) return;
    await deckDelete(selected).catch(() => undefined);
    onSelect(null);
    open({ kind: "idle" });
  }

  const keys = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void submit();
    } else if (e.key === "Escape") {
      e.preventDefault();
      open({ kind: "idle" });
    }
  };

  const editable = selected !== null && selected !== DEFAULT_DECK;
  const current = decks.find((d) => d.name === selected);

  return (
    <div>
      <div role="radiogroup" aria-label={t("memory.decks.label")} className="flex flex-wrap items-center gap-2">
        <button type="button" role="radio" aria-checked={selected === null} onClick={() => onSelect(null)} className={chip(selected === null)}>
          {t("memory.decks.all")}
          <span className="tabular-nums opacity-70">{total}</span>
        </button>
        {decks.map((d) => (
          <button
            key={d.name}
            type="button"
            role="radio"
            aria-checked={selected === d.name}
            onClick={() => {
              onSelect(d.name);
              if (mode.kind !== "add") open({ kind: "idle" });
            }}
            className={chip(selected === d.name)}
          >
            {d.name}
            <span className="tabular-nums opacity-70">{d.total}</span>
          </button>
        ))}
        {mode.kind === "add" ? (
          <input
            autoFocus
            value={name}
            maxLength={40}
            onChange={(e) => {
              setName(e.target.value);
              setError(null);
            }}
            onKeyDown={keys}
            onBlur={() => !name.trim() && open({ kind: "idle" })}
            placeholder={t("memory.decks.newPlaceholder")}
            aria-label={t("memory.decks.add")}
            className={input}
          />
        ) : (
          <button type="button" onClick={() => open({ kind: "add" })} className="h-9 rounded-full px-3 text-sm text-primary hover:bg-card">
            + {t("memory.decks.add")}
          </button>
        )}
      </div>

      <AnimatePresence initial={false}>
        {(current || error) && (
          <motion.div
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            transition={soft(0.2)}
            className="overflow-hidden"
          >
            <div className="flex flex-wrap items-center gap-2 pt-2 text-sm">
              {error && (
                <span role="alert" className="text-danger">
                  {error}
                </span>
              )}
              {editable && mode.kind === "rename" && (
                <>
                  <input
                    autoFocus
                    value={name}
                    maxLength={40}
                    onChange={(e) => {
                      setName(e.target.value);
                      setError(null);
                    }}
                    onKeyDown={keys}
                    aria-label={t("memory.decks.rename")}
                    className={input}
                  />
                  <button type="button" onClick={() => void submit()} className="h-8 rounded-full bg-primary px-4 font-semibold text-on-primary">
                    {t("memory.decks.save")}
                  </button>
                  <button type="button" onClick={() => open({ kind: "idle" })} className="h-8 rounded-full px-3 text-muted hover:text-ink">
                    {t("memory.decks.cancel")}
                  </button>
                </>
              )}
              {editable && mode.kind === "confirmDelete" && (
                <>
                  <span className="text-muted">{t("memory.decks.deleteConfirm")}</span>
                  <button type="button" onClick={() => void remove()} className="h-8 rounded-full bg-danger px-4 font-semibold text-on-primary">
                    {t("memory.decks.deleteYes")}
                  </button>
                  <button type="button" onClick={() => open({ kind: "idle" })} className="h-8 rounded-full px-3 text-muted hover:text-ink">
                    {t("memory.decks.cancel")}
                  </button>
                </>
              )}
              {current && mode.kind !== "rename" && mode.kind !== "confirmDelete" && <DeckExam key={current.name} deck={current} />}
              {editable && (mode.kind === "idle" || mode.kind === "add") && (
                <>
                  <button type="button" onClick={() => open({ kind: "rename" }, selected)} className="h-8 rounded-full px-3 text-muted hover:bg-card hover:text-ink">
                    {t("memory.decks.rename")}
                  </button>
                  <button type="button" onClick={() => open({ kind: "confirmDelete" })} className="h-8 rounded-full px-3 text-muted hover:bg-card hover:text-danger">
                    {t("memory.decks.delete")}
                  </button>
                </>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
