import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { reviewAnswer } from "../shared/api";
import { speak } from "../shared/speech";
import type { Card, Rating } from "../shared/types";
import { enterStartsTask } from "./keys";
import { answer, createSession, current, progress } from "./session";

const RATINGS: Rating[] = ["again", "hard", "good", "easy"];

function shortDuration(secs: number): string {
  if (secs < 3600) return `${Math.max(1, Math.round(secs / 60))} dk`;
  if (secs < 86_400) return `${Math.round(secs / 3600)} sa`;
  if (secs < 30 * 86_400) return `${Math.round(secs / 86_400)} g`;
  if (secs < 365 * 86_400) return `${Math.round(secs / (30 * 86_400))} ay`;
  return `${Math.round(secs / (365 * 86_400))} yıl`;
}

interface Props {
  cards: Card[];
  previews: [number, number, number, number][];
  blurExposure: boolean;
  finished: boolean;
  onFinish: (count: number) => void;
  onQuit: () => void;
}

function Speaker({ text }: { text: string }) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      onClick={() => speak(text)}
      aria-label={t("review.listen")}
      className="grid h-9 w-9 shrink-0 place-items-center rounded-full text-primary hover:bg-soft"
    >
      <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M4 10v4h4l5 4V6L8 10H4ZM16.5 8.5a5 5 0 0 1 0 7" />
      </svg>
    </button>
  );
}

export default function ReviewSession({ cards, previews, blurExposure, finished, onFinish, onQuit }: Props) {
  const { t } = useTranslation();
  const [session, setSession] = useState(() => createSession(cards));
  const [revealed, setRevealed] = useState(false);
  const [busy, setBusy] = useState(false);
  // İpuçları kart başına tutulur ve her cevaptan sonra sunucudan gelen yeni değerle güncellenir.
  const [hints, setHints] = useState<Record<string, [number, number, number, number]>>(() =>
    Object.fromEntries(cards.map((c, i) => [c.id, previews[i]])),
  );
  const card = current(session);
  const { done, total } = progress(session);
  const preview = card ? hints[card.id] : undefined;

  const rate = useCallback(
    async (r: Rating) => {
      if (!card || busy) return;
      setBusy(true);
      try {
        const res = await reviewAnswer(card.id, r);
        setHints((h) => ({ ...h, [card.id]: res.previews }));
      } catch {
        // kart silinmiş olabilir: oturumda ilerlemeye devam
      }
      const next = answer(session, r);
      setSession(next);
      setRevealed(false);
      setBusy(false);
      if (!current(next)) onFinish(progress(next).done);
    },
    [card, busy, session, onFinish],
  );

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (finished) return;
      if (e.key === "Escape") onQuit();
      else if (!revealed && (e.key === " " || enterStartsTask(e.key, e.target))) {
        e.preventDefault();
        setRevealed(true);
      } else if (revealed && card?.kind === "qa" && ["1", "2", "3", "4"].includes(e.key)) void rate(RATINGS[Number(e.key) - 1]);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [revealed, card, rate, onQuit, finished]);

  if (finished || !card) {
    return (
      <div className="py-6 text-center">
        <p className="font-display text-[24px] font-extrabold">{t("review.finished", { count: done })}</p>
      </div>
    );
  }

  const exposure = card.kind === "exposure";

  return (
    <div>
      <div className="flex items-center justify-between">
        <p className="font-display text-[15px] font-bold text-primary-strong">
          {t("review.kicker")} · {t("review.progress", { done: Math.min(done + 1, total), total })}
        </p>
        <button type="button" onClick={onQuit} className="rounded-full px-3 py-1 text-sm text-muted hover:text-ink">
          {t("review.quit")}
        </button>
      </div>
      <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-soft" aria-hidden="true">
        <motion.div className="h-full rounded-full bg-primary" animate={{ width: `${(done / total) * 100}%` }} />
      </div>

      <div className="mt-5 [perspective:900px]">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={card.id + String(session.requeued[card.id] ?? 0)}
            initial={{ opacity: 0, x: 24 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -24 }}
            transition={{ duration: 0.18 }}
          >
            {exposure ? (
              <div className="flex min-h-[96px] items-center gap-2 rounded-2xl bg-soft px-4 py-4">
                <p
                  className="flex-1 text-[19px] font-semibold leading-snug transition-[filter] duration-300"
                  style={{ filter: blurExposure && !revealed ? "blur(8px)" : "none" }}
                  aria-hidden={blurExposure && !revealed}
                >
                  {card.front}
                </p>
                {(revealed || !blurExposure) && <Speaker text={card.front} />}
              </div>
            ) : (
              <motion.div
                className="grid min-h-[110px] [transform-style:preserve-3d]"
                animate={{ rotateY: revealed ? 180 : 0 }}
                transition={{ type: "spring", stiffness: 220, damping: 24 }}
              >
                <div
                  className="flex max-h-[150px] items-center gap-2 overflow-y-auto rounded-2xl bg-soft px-4 py-3 [backface-visibility:hidden] [grid-area:1/1]"
                  aria-hidden={revealed}
                >
                  <p className="flex-1 break-words text-[20px] font-extrabold leading-tight">{card.front}</p>
                  <Speaker text={card.front} />
                </div>
                <div
                  className="flex max-h-[150px] flex-col justify-center overflow-y-auto rounded-2xl bg-primary px-4 py-3 text-on-primary [backface-visibility:hidden] [grid-area:1/1] [transform:rotateY(180deg)]"
                  aria-hidden={!revealed}
                >
                  <p className="line-clamp-1 text-sm opacity-80">{card.front}</p>
                  <p className="break-words text-[20px] font-extrabold leading-tight">{card.back}</p>
                </div>
              </motion.div>
            )}
          </motion.div>
        </AnimatePresence>
      </div>

      <div className="mt-5">
        {!revealed && (exposure ? blurExposure : true) ? (
          <button
            type="button"
            onClick={() => setRevealed(true)}
            className="w-full rounded-full bg-primary py-3 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98]"
          >
            {exposure ? t("review.reveal") : t("review.show")}
          </button>
        ) : exposure ? (
          <div className="flex gap-2">
            <button type="button" disabled={busy} onClick={() => void rate("again")} className="flex-1 rounded-full bg-soft py-3 font-medium hover:bg-line">
              {t("review.showAgain")}
            </button>
            <button type="button" disabled={busy} onClick={() => void rate("good")} className="flex-1 rounded-full bg-success py-3 font-semibold text-on-success">
              {t("review.inMind")}
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-4 gap-2">
            {RATINGS.map((r, i) => (
              <button
                key={r}
                type="button"
                disabled={busy}
                onClick={() => void rate(r)}
                className={`flex flex-col items-center rounded-2xl py-2 transition-transform hover:scale-[1.03] active:scale-[0.97] ${
                  r === "again" ? "bg-soft text-danger" : r === "good" ? "bg-success text-on-success" : r === "easy" ? "bg-primary text-on-primary" : "bg-soft"
                }`}
              >
                <span className="text-sm font-semibold">{t(`review.ratings.${r}`)}</span>
                <span className="text-xs tabular-nums opacity-80">{preview ? shortDuration(preview[i]) : ""}</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
