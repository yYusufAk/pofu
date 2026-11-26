import confetti from "canvas-confetti";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { onPopupShow, popupAction, popupClose, popupCurrent, popupReminderAction, popupSaveFirstStep } from "../shared/api";
import { chime } from "../shared/sound";
import { applyTheme } from "../shared/theme";
import type { PopupActionKind, PopupItem, PopupPayload, ReminderAction, SnoozeChoice } from "../shared/types";
import Pofu, { type Mood } from "../shared/Pofu";
import BreakdownPrompt from "./BreakdownPrompt";
import ReminderPopup from "./ReminderPopup";
import ReviewSession from "./ReviewSession";
import SnoozeChips from "./SnoozeChips";
import TaskPopup from "./TaskPopup";

export type Mode = "task" | "snoozeChips" | "breakdown" | "celebrating";
type Exit = "fade" | "sink";

const CONFETTI_COLORS = ["#4F6BF5", "#FFC83D", "#2FBF8A", "#B9C6FF"];

export default function PopupApp() {
  const [item, setItem] = useState<PopupItem | null>(null);
  const [mode, setMode] = useState<Mode>("task");
  const [exit, setExit] = useState<Exit>("fade");
  const confettiCanvas = useRef<HTMLCanvasElement>(null);
  // Bir eylem sürerken (kutlama dahil) ikinci tıklama/Esc yok sayılır: çift erteleme veya bitmiş işi erteleme olmaz.
  const busy = useRef(false);
  const prefs = useRef({ sound: true, mascot: true });
  const [mood, setMood] = useState<Mood>("wave");
  const [arriving, setArriving] = useState(true);
  const moodTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    const show = (payload: PopupPayload) => {
      const p = payload.item;
      prefs.current = { sound: payload.soundEnabled, mascot: payload.mascotEnabled };
      applyTheme(payload.theme);
      if (payload.soundEnabled) chime(p.kind);
      setArriving(true);
      setMood("idle");
      clearTimeout(moodTimer.current);
      busy.current = false;
      setExit("fade");
      setMode("task");
      setItem(p);
    };
    const un = onPopupShow(show);
    // İçerik alınamazsa (öğe silindi vb.) görünmez pencere ekranda kalmasın.
    void popupCurrent()
      .then((p) => (p ? show(p) : undefined))
      .catch(() => void popupClose());
    return () => void un.then((f) => f());
  }, []);

  const leave = useCallback((how: Exit = "fade") => {
    if (how === "sink") setMood("sleepy");
    setExit(how);
    setItem(null);
  }, []);

  const celebrate = useCallback((holdMs = 700) => {
    setMode("celebrating");
    setMood(holdMs > 700 ? "cheer" : "happy");
    if (prefs.current.sound) chime("done");
    if (confettiCanvas.current) {
      const fire = confetti.create(confettiCanvas.current, { resize: true });
      void fire({ particleCount: 40, spread: 70, startVelocity: 28, origin: { x: 0.5, y: 0.55 }, colors: CONFETTI_COLORS, ticks: 120 });
    }
    setTimeout(() => leave("fade"), holdMs);
  }, [leave]);

  async function act(kind: PopupActionKind, snooze?: SnoozeChoice) {
    if (item?.kind !== "task" || busy.current) return;
    busy.current = true;
    try {
      const out = await popupAction(item.task.id, kind, snooze);
      if (kind === "done") {
        celebrate();
      } else if (kind === "snooze" && out.offerBreakdown) {
        busy.current = false;
        setMood("sympathetic");
        setMode("breakdown");
      } else {
        leave(kind === "snooze" || kind === "notToday" ? "sink" : "fade");
      }
    } catch {
      leave("fade");
    }
  }

  const reminderAct = useCallback(
    async (a: ReminderAction) => {
      if (item?.kind !== "reminder" || busy.current) return;
      busy.current = true;
      try {
        await popupReminderAction(item.reminder.id, a);
        if (a === "done") celebrate();
        else leave("sink");
      } catch {
        leave("fade");
      }
    },
    [item, celebrate, leave],
  );

  async function saveStep(step: string, startNow: boolean) {
    if (item?.kind !== "task" || busy.current) return;
    busy.current = true;
    try {
      if (step.trim()) await popupSaveFirstStep(item.task.id, step);
      if (startNow) await popupAction(item.task.id, "started");
    } finally {
      leave("fade");
    }
  }

  const exitAnim = exit === "sink" ? { opacity: 0, y: 24 } : { opacity: 0, scale: 0.96 };
  const key = !item ? "" : item.kind === "task" ? item.task.id + item.task.updatedAt : item.kind === "reminder" ? item.reminder.id + item.reminder.updatedAt : `review-${item.cards[0]?.id}`;
  const label = !item ? "" : item.kind === "task" ? item.task.title : item.kind === "reminder" ? item.reminder.title : "Tekrar zamanı";

  return (
    // pt-12: kartın üstünde Pofu (ve tezahürat yıldızları) için yer; uzun kartlarda kafası kesilmesin.
    <div className="grid h-screen w-screen place-items-center pt-12 pb-2">
      <canvas ref={confettiCanvas} className="pointer-events-none fixed inset-0 h-full w-full" />
      <AnimatePresence onExitComplete={() => void popupClose()}>
        {item && (
          <motion.div
            key={key}
            role="dialog"
            aria-live="polite"
            aria-label={label}
            initial={{ opacity: 0, scale: 0.92, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ ...exitAnim, transition: { duration: 0.18 } }}
            transition={{ type: "spring", stiffness: 260, damping: 22 }}
            className="relative w-[420px] rounded-[var(--radius-card)] bg-card p-6 text-ink shadow-[var(--shadow-lift)]"
          >
            {prefs.current.mascot && (
              <motion.div
                className="pointer-events-none absolute -top-11 right-5"
                initial={{ x: 150, opacity: 0 }}
                animate={{ x: 0, opacity: 1 }}
                transition={{ x: { duration: 1, ease: "linear" }, opacity: { duration: 0.2 } }}
                onAnimationComplete={() => {
                  if (!arriving) return;
                  setArriving(false);
                  setMood((m) => (m === "idle" ? "wave" : m));
                  moodTimer.current = setTimeout(() => setMood((m) => (m === "wave" ? "idle" : m)), 2400);
                }}
              >
                {/* sağdan sola yürürken yüzü gittiği yöne döner */}
                <div style={{ transform: `scaleX(${arriving ? -1 : 1})` }}>
                  <Pofu mood={mood} size={72} walking={arriving} />
                </div>
              </motion.div>
            )}
            {item.kind === "review" ? (
              <ReviewSession
                cards={item.cards}
                previews={item.previews}
                blurExposure={item.blurExposure}
                finished={mode === "celebrating"}
                onFinish={() => celebrate(1600)}
                onQuit={() => leave("sink")}
              />
            ) : item.kind === "reminder" ? (
              <ReminderPopup reminder={item.reminder} celebrating={mode === "celebrating"} onAction={(a) => void reminderAct(a)} />
            ) : mode === "breakdown" ? (
              <BreakdownPrompt onSave={(s) => void saveStep(s, false)} onStart={(s) => void saveStep(s, true)} onDismiss={() => leave("sink")} />
            ) : (
              <TaskPopup
                task={item.task}
                mode={mode}
                onStarted={() => void act("started")}
                onDone={() => void act("done")}
                onSnoozeOpen={() => setMode("snoozeChips")}
                onNotToday={() => void act("notToday")}
                onDelete={() => void act("delete")}
                onEscape={() => void act("snooze", "min10")}
              >
                {mode === "snoozeChips" && <SnoozeChips onPick={(c) => void act("snooze", c)} />}
              </TaskPopup>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
