import { motion } from "motion/react";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { focusCurrent, focusEnd, focusTogglePause, onFocusChanged, settingsGet } from "../shared/api";
import { elapsedSecs, focusClock } from "../shared/focusTime";
import { formatMinutes } from "../shared/format";
import { popupCard, soft } from "../shared/motion";
import Pofu from "../shared/Pofu";
import { chime } from "../shared/sound";
import { applyTheme } from "../shared/theme";
import type { FocusSession } from "../shared/types";

const R = 21;
const LEN = 2 * Math.PI * R;

function RoundButton({ label, onClick, tone, children }: { label: string; onClick: () => void; tone?: "success"; children: ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={label}
      title={label}
      className={`grid h-8 w-8 shrink-0 place-items-center rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
        tone === "success" ? "bg-success text-on-success hover:opacity-90" : "text-muted hover:bg-soft hover:text-ink"
      }`}
    >
      <svg width={16} height={16} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        {children}
      </svg>
    </button>
  );
}

/** Köşedeki odak hapı: kalan süre, duraklat, bitirdim, bırak. Boş yerinden tutulup sürüklenir. */
export default function FocusPill() {
  const { t } = useTranslation();
  const [session, setSession] = useState<FocusSession | null>(null);
  const [now, setNow] = useState(() => Date.now() / 1000);
  const [finishing, setFinishing] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const [prefs, setPrefs] = useState({ mascot: true, sound: true });

  const refresh = useCallback(async () => {
    const [s, settings] = await Promise.all([focusCurrent(), settingsGet()]);
    applyTheme(settings.theme);
    setPrefs({ mascot: settings.mascotEnabled, sound: settings.soundEnabled });
    setSession(s);
    setFinishing(false);
    setSaved(null);
    setNow(Date.now() / 1000);
  }, []);

  useEffect(() => {
    void refresh();
    const un = onFocusChanged(() => void refresh());
    const tick = setInterval(() => setNow(Date.now() / 1000), 500);
    return () => {
      void un.then((f) => f());
      clearInterval(tick);
    };
  }, [refresh]);

  if (!session) return null;
  const { text, progress, over } = focusClock(session, now);
  const rest = session.phase === "break";
  const paused = session.pausedAt !== null;
  const label = saved ? saved : paused ? t("focus.paused") : over ? t(rest ? "focus.breakOver" : "focus.over") : rest ? t("focus.break") : session.title;

  /** Bitirince ya da bırakınca çalışılan süre kendiliğinden kaydedilir; kısa bir an gösterilir. */
  function end(done: boolean) {
    if (finishing || !session) return;
    setFinishing(true);
    if (done && prefs.sound) chime("done");
    const min = rest ? 0 : Math.floor(elapsedSecs(session, Date.now() / 1000) / 60);
    if (min >= 1) setSaved(t("focus.saved", { time: formatMinutes(min) }));
    // Halka dolsun, sonra kapansın.
    setTimeout(() => void focusEnd(done), min >= 1 ? 1400 : 650);
  }
  const finish = () => end(true);

  return (
    <div className="grid h-screen w-screen place-items-center">
      <motion.div
        data-tauri-drag-region
        role="timer"
        aria-label={`${session.title}: ${text}`}
        initial={popupCard.initial}
        animate={popupCard.animate}
        transition={popupCard.transition}
        className="flex h-[62px] w-[306px] cursor-grab select-none items-center gap-2 rounded-full bg-card pl-1.5 pr-3 text-ink shadow-[var(--shadow-float)] ring-1 ring-line active:cursor-grabbing"
      >
        <span className="pointer-events-none relative grid h-[50px] w-[50px] shrink-0 place-items-center">
          <svg width={50} height={50} viewBox="0 0 50 50" className="absolute inset-0 -rotate-90" aria-hidden="true">
            <circle cx={25} cy={25} r={R} fill="none" stroke="var(--color-soft)" strokeWidth={4} />
            <motion.circle
              cx={25}
              cy={25}
              r={R}
              fill="none"
              stroke={finishing || rest ? "var(--color-success)" : over ? "var(--color-sun)" : "var(--color-primary)"}
              strokeWidth={4}
              strokeLinecap="round"
              strokeDasharray={LEN}
              initial={false}
              animate={{ strokeDashoffset: LEN * (1 - (finishing ? 1 : progress)), opacity: paused ? 0.45 : 1 }}
              transition={soft(0.5)}
            />
          </svg>
          {prefs.mascot ? (
            <Pofu size={32} mood={finishing ? "happy" : paused || rest ? "sleepy" : over ? "happy" : "idle"} />
          ) : (
            <span className="h-2.5 w-2.5 rounded-full bg-primary" />
          )}
        </span>
        <span className="pointer-events-none min-w-0 flex-1">
          <span className={`block font-display text-[20px] font-extrabold leading-none tabular-nums ${paused ? "text-muted" : ""}`}>{text}</span>
          <span className="mt-1 block truncate text-xs text-muted">{label}</span>
        </span>
        <RoundButton label={t(paused ? "focus.resume" : "focus.pause")} onClick={() => void focusTogglePause()}>
          {paused ? <path d="M8 5.5v13l10.5-6.5L8 5.5Z" /> : <path d="M8.5 6v12M15.5 6v12" />}
        </RoundButton>
        {!rest && (
          <RoundButton label={t(session.taskId ? "focus.doneTask" : "focus.done")} onClick={finish} tone="success">
            <path d="M5 12.5l4.5 4.5L19 7.5" />
          </RoundButton>
        )}
        <RoundButton label={t(rest ? "focus.endBreak" : "focus.stop")} onClick={() => end(false)}>
          <path d="M7 7l10 10M17 7L7 17" />
        </RoundButton>
      </motion.div>
    </div>
  );
}
