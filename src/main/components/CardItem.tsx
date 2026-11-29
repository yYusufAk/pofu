import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { cardDelete, cardSetDeck, cardUpdate } from "../../shared/api";
import { languageLabel } from "../../shared/cardLabels";
import { listItem, soft } from "../../shared/motion";
import { recall } from "../../shared/recall";
import { formatNext } from "../../shared/rules";
import { speak } from "../../shared/speech";
import type { Card } from "../../shared/types";
import Icon from "./Icon";

const field =
  "w-full resize-none rounded-xl bg-soft px-3 py-2 text-[15px] leading-snug outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary";
const iconBtn =
  "grid h-8 w-8 shrink-0 place-items-center rounded-full text-muted opacity-0 transition-opacity focus-visible:opacity-100 group-hover:opacity-100";

/** Kartın satır içi düzenleyicisi. Öğrenme ilerlemesi korunur. */
function CardEditor({ card, onClose }: { card: Card; onClose: () => void }) {
  const { t } = useTranslation();
  const [front, setFront] = useState(card.front);
  const [back, setBack] = useState(card.back ?? "");
  const [error, setError] = useState(false);
  const lang = languageLabel(card.deck, t("memory.langs", { returnObjects: true }) as Record<string, string>);

  async function save() {
    if (!front.trim()) return;
    try {
      await cardUpdate(card.id, front, back.trim() || null);
      onClose();
    } catch {
      setError(true);
    }
  }

  return (
    <motion.form
      initial={{ opacity: 0, height: 0 }}
      animate={{ opacity: 1, height: "auto" }}
      exit={{ opacity: 0, height: 0 }}
      transition={soft(0.24)}
      className="overflow-hidden"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onClose();
        } else if (e.key === "Enter" && !e.shiftKey && e.target instanceof HTMLTextAreaElement) {
          e.preventDefault();
          void save();
        }
      }}
    >
      <div className="space-y-2 rounded-2xl bg-card px-4 pb-4 pt-2 shadow-[var(--shadow-soft)]">
        <label className="block text-sm text-muted">
          {lang ?? t("memory.front")}
          <textarea autoFocus rows={2} maxLength={500} value={front} onChange={(e) => setFront(e.target.value)} className={`${field} mt-1 text-ink`} />
        </label>
        <label className="block text-sm text-muted">
          {t(lang ? "memory.langBack" : "memory.back")}
          <textarea
            rows={2}
            maxLength={500}
            value={back}
            onChange={(e) => setBack(e.target.value)}
            placeholder={t(lang ? "memory.langBackPlaceholder" : "memory.backPlaceholder")}
            className={`${field} mt-1 text-ink`}
          />
        </label>
        <div className="flex items-center justify-end gap-2">
          <p className="mr-auto text-sm text-muted">{error ? <span className="text-danger">{t("memory.editError")}</span> : t("memory.editHint")}</p>
          <button type="button" onClick={onClose} className="rounded-full px-4 py-2 text-sm text-muted hover:text-ink">
            {t("memory.cancel")}
          </button>
          <button
            type="submit"
            disabled={!front.trim()}
            className="rounded-full bg-primary px-5 py-2 text-sm font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
          >
            {t("memory.save")}
          </button>
        </div>
      </div>
    </motion.form>
  );
}

/** `decks`: taşınabilecek kategoriler; `showDeck`: "Tümü" görünümünde kategori her zaman görünür. */
export default function CardItem({ card, decks, showDeck }: { card: Card; decks: string[]; showDeck: boolean }) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState(false);
  const chance = recall(card, Date.now() / 1000);
  const when = card.state === "new" ? t("memory.isNew") : card.dueAt ? t("memory.next", { when: formatNext(card.dueAt, new Date()) }) : "";

  return (
    <motion.li layout initial={listItem.initial} animate={listItem.animate} exit={listItem.exit}>
      <div className="group flex items-center gap-4 rounded-2xl px-3 py-3 hover:bg-card">
        <button
          type="button"
          onClick={() => speak(card.front)}
          aria-label={`${t("memory.listen")}: ${card.front}`}
          className="grid h-10 w-10 shrink-0 place-items-center rounded-2xl bg-soft text-primary hover:bg-line"
        >
          <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M4 10v4h4l5 4V6L8 10H4ZM16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12" />
          </svg>
        </button>
        <button
          type="button"
          aria-expanded={editing}
          title={t("memory.edit")}
          onClick={() => setEditing(!editing)}
          className="min-w-0 flex-1 rounded-lg text-left focus-visible:outline-2 focus-visible:outline-primary"
        >
          <span className="block truncate text-[16px] font-medium">{card.front}</span>
          <span className="block truncate text-sm text-muted">
            {card.kind === "exposure" ? <span className="rounded-md bg-soft px-1.5 py-0.5 text-xs">{t("memory.exposureTag")}</span> : card.back}
          </span>
        </button>
        <select
          value={card.deck}
          onChange={(e) => void cardSetDeck(card.id, e.target.value)}
          aria-label={t("memory.decks.move")}
          title={t("memory.decks.move")}
          className={`max-w-32 shrink-0 cursor-pointer truncate rounded-lg bg-soft px-2 py-1 text-xs text-muted outline-none transition-opacity hover:text-ink focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-primary ${
            showDeck ? "" : "opacity-0 group-hover:opacity-100"
          }`}
        >
          {(decks.includes(card.deck) ? decks : [card.deck, ...decks]).map((d) => (
            <option key={d} value={d}>
              {d}
            </option>
          ))}
        </select>
        <span className={`shrink-0 text-right text-sm tabular-nums ${card.state === "new" ? "text-primary" : "text-muted"}`}>
          <span className="block">{when}</span>
          {chance !== null && (
            <span className={`block text-xs ${chance < 0.8 ? "text-primary-strong" : ""}`} title={t("memory.recallHint")}>
              {t("memory.recall", { pct: Math.round(chance * 100) })}
            </span>
          )}
        </span>
        <span className="-mr-1 flex shrink-0">
          <button type="button" onClick={() => setEditing(!editing)} aria-label={t("memory.edit")} aria-expanded={editing} className={`${iconBtn} hover:text-ink`}>
            <Icon name="pencil" size={17} />
          </button>
          <button type="button" onClick={() => void cardDelete(card.id)} aria-label={t("memory.delete")} className={`${iconBtn} hover:text-danger`}>
            <Icon name="trash" size={18} />
          </button>
        </span>
      </div>
      <AnimatePresence initial={false}>{editing && <CardEditor card={card} onClose={() => setEditing(false)} />}</AnimatePresence>
    </motion.li>
  );
}
