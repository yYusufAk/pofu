import { motion } from "motion/react";
import { useTranslation } from "react-i18next";
import { cardDelete } from "../../shared/api";
import { formatNext } from "../../shared/rules";
import { speak } from "../../shared/speech";
import type { Card } from "../../shared/types";
import Icon from "./Icon";

export default function CardItem({ card }: { card: Card }) {
  const { t } = useTranslation();
  const when = card.state === "new" ? t("memory.isNew") : card.dueAt ? t("memory.next", { when: formatNext(card.dueAt, new Date()) }) : "";

  return (
    <motion.li
      layout
      initial={{ opacity: 0, y: -6 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, height: 0 }}
      transition={{ type: "spring", stiffness: 380, damping: 32 }}
      className="group flex items-center gap-4 rounded-2xl px-3 py-3 hover:bg-card"
    >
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
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[16px] font-medium">{card.front}</span>
        <span className="block truncate text-sm text-muted">
          {card.kind === "exposure" ? <span className="rounded-md bg-soft px-1.5 py-0.5 text-xs">{t("memory.exposureTag")}</span> : card.back}
        </span>
      </span>
      <span className={`shrink-0 text-sm tabular-nums ${card.state === "new" ? "text-primary" : "text-muted"}`}>{when}</span>
      <button
        type="button"
        onClick={() => void cardDelete(card.id)}
        aria-label={t("memory.delete")}
        className="grid h-8 w-8 shrink-0 place-items-center rounded-full text-muted opacity-0 transition-opacity hover:text-danger focus-visible:opacity-100 group-hover:opacity-100"
      >
        <Icon name="trash" size={18} />
      </button>
    </motion.li>
  );
}
