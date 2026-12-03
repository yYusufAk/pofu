import { AnimatePresence, motion } from "motion/react";
import { step } from "../shared/motion";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { type Verdict, checkAnswer, suggestedRating } from "../shared/answerCheck";
import { reviewAnswer, reviewPracticeAnswer, settingsSetTyped } from "../shared/api";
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
  /** Az önce unutulanların kısa tekrarı. */
  short: boolean;
  /** Serbest tekrar: cevaplar zamanlamayı değiştirmez, aralık ipuçları gösterilmez. */
  practice?: boolean;
  /** Cevaplar yazılarak verilir (pop-up'taki klavye düğmesiyle değiştirilebilir). */
  typed: boolean;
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

const isField = (target: EventTarget | null) => target instanceof HTMLInputElement;

export default function ReviewSession({ cards, previews, short, practice = false, typed: typedInitially, finished, onFinish, onQuit }: Props) {
  const { t } = useTranslation();
  const [session, setSession] = useState(() => createSession(cards));
  const [revealed, setRevealed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [typed, setTyped] = useState(typedInitially);
  const [text, setText] = useState("");
  const [verdict, setVerdict] = useState<Verdict | null>(null);
  // İpuçları kart başına tutulur ve her cevaptan sonra sunucudan gelen yeni değerle güncellenir.
  const [hints, setHints] = useState<Record<string, [number, number, number, number]>>(() =>
    Object.fromEntries(cards.map((c, i) => [c.id, previews[i]])),
  );
  const card = current(session);
  const { done, total } = progress(session);
  const preview = card ? hints[card.id] : undefined;
  const exposure = card?.kind === "exposure";
  const typing = typed && !exposure && !revealed;
  const suggested = revealed && verdict ? suggestedRating(verdict) : null;

  const rate = useCallback(
    async (r: Rating) => {
      if (!card || busy) return;
      setBusy(true);
      try {
        if (practice) {
          await reviewPracticeAnswer(card.id, r);
        } else {
          const res = await reviewAnswer(card.id, r);
          setHints((h) => ({ ...h, [card.id]: res.previews }));
        }
      } catch {
        // kart silinmiş olabilir: oturumda ilerlemeye devam
      }
      const next = answer(session, r);
      setSession(next);
      setRevealed(false);
      setText("");
      setVerdict(null);
      setBusy(false);
      if (!current(next)) onFinish(progress(next).done);
    },
    [card, busy, session, onFinish, practice],
  );

  const check = useCallback(() => {
    if (!card?.back) return;
    setVerdict(checkAnswer(text, card.back));
    setRevealed(true);
  }, [card, text]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (finished || e.repeat) return;
      if (e.key === "Escape") onQuit();
      else if (typing) return; // yazarken harfler ve Enter kutunun işidir
      else if (!revealed && !exposure && ((e.key === " " && !isField(e.target)) || enterStartsTask(e.key, e.target))) {
        e.preventDefault();
        setRevealed(true);
      } else if ((revealed || exposure) && ["1", "2", "3", "4"].includes(e.key)) void rate(RATINGS[Number(e.key) - 1]);
      else if (suggested && enterStartsTask(e.key, e.target)) {
        e.preventDefault();
        void rate(suggested);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [revealed, exposure, typing, suggested, rate, onQuit, finished]);

  function toggleTyped() {
    const on = !typed;
    setTyped(on);
    setText("");
    void settingsSetTyped(on).catch(() => undefined);
  }

  if (finished || !card) {
    return (
      <div className="py-6 text-center">
        <p className="font-display text-[24px] font-extrabold">{t("review.finished", { count: done })}</p>
      </div>
    );
  }

  return (
    <div>
      <div className="flex items-center justify-between">
        <p className="font-display text-[15px] font-bold text-primary-strong">
          {t(practice ? "review.practiceKicker" : short ? "review.shortKicker" : "review.kicker")} · {t("review.progress", { done: Math.min(done + 1, total), total })}
        </p>
        <span className="flex items-center">
          {cards.some((c) => c.kind === "qa") && (
            <button
              type="button"
              aria-pressed={typed}
              onClick={toggleTyped}
              aria-label={t("review.typed")}
              title={t("review.typed")}
              className={`grid h-8 w-8 place-items-center rounded-full ${typed ? "bg-soft text-primary" : "text-muted hover:text-ink"}`}
            >
              <svg width={18} height={18} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M4 7h16a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1ZM7 10.5h.01M11 10.5h.01M15 10.5h.01M17.5 10.5h.01M8 13.8h8" />
              </svg>
            </button>
          )}
          <button type="button" onClick={onQuit} className="rounded-full px-3 py-1 text-sm text-muted hover:text-ink">
            {t("review.quit")}
          </button>
        </span>
      </div>
      <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-soft" aria-hidden="true">
        <motion.div className="h-full rounded-full bg-primary" animate={{ width: `${(done / total) * 100}%` }} />
      </div>

      <div className="mt-5 [perspective:900px]">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div key={card.id} {...step(14)}>
            {exposure ? (
              <div className="flex min-h-[96px] items-center gap-2 rounded-2xl bg-soft px-4 py-4">
                <p className="flex-1 text-[19px] font-semibold leading-snug">{card.front}</p>
                <Speaker text={card.front} />
              </div>
            ) : (
              <motion.div
                className="grid min-h-[110px] [transform-style:preserve-3d]"
                animate={{ rotateY: revealed ? 180 : 0 }}
                transition={{ type: "spring", stiffness: 190, damping: 24 }}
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

      {verdict && revealed && (
        <p role="status" className="mt-3 truncate text-center text-sm">
          <span className={`font-semibold ${verdict === "correct" ? "text-success" : verdict === "close" ? "text-primary-strong" : "text-muted"}`}>{t(`review.verdict.${verdict}`)}</span>
          {verdict !== "correct" && text.trim() && <span className="text-muted"> {t("review.yours", { answer: text.trim() })}</span>}
        </p>
      )}

      <div className="mt-4">
        {typing ? (
          <form
            className="flex gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              check();
            }}
          >
            <input
              key={card.id}
              autoFocus
              value={text}
              maxLength={500}
              onChange={(e) => setText(e.target.value)}
              placeholder={t("review.typeAnswer")}
              aria-label={t("review.typeAnswer")}
              autoComplete="off"
              spellCheck={false}
              className="min-w-0 flex-1 rounded-full bg-soft px-5 py-3 outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
            />
            <button type="submit" className="rounded-full bg-primary px-5 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98]">
              {t(text.trim() ? "review.check" : "review.dontKnow")}
            </button>
          </form>
        ) : !revealed && !exposure ? (
          <button
            type="button"
            onClick={() => setRevealed(true)}
            className="w-full rounded-full bg-primary py-3 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98]"
          >
            {t("review.show")}
          </button>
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
                } ${suggested === r ? "outline-2 outline-offset-2 outline-sun" : ""}`}
              >
                <span className="text-sm font-semibold">{t(`review.ratings.${r}`)}</span>
                <span className="text-xs tabular-nums opacity-80">{preview && !practice ? shortDuration(preview[i]) : ""}</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
