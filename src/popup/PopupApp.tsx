import confetti from "canvas-confetti";
import { popupCard, soft } from "../shared/motion";
import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  focusCheckin,
  focusStart,
  onPopupShow,
  popupAction,
  popupBusy,
  popupClose,
  popupCurrent,
  popupReminderAction,
  popupSaveFirstStep,
  popupStartReview,
  ritualAnswer,
  ritualEveningSave,
  ritualMorningSave,
} from "../shared/api";
import { type ChimeKind, chime } from "../shared/sound";
import { applyTheme } from "../shared/theme";
import type { FocusAnswer, PopupActionKind, PopupItem, PopupPayload, ReminderAction, SnoozeChoice } from "../shared/types";
import Pofu, { type Mood } from "../shared/Pofu";
import BreakdownPrompt from "./BreakdownPrompt";
import BusyRow from "./BusyRow";
import EveningPopup from "./EveningPopup";
import FocusPopup from "./FocusPopup";
import MorningPopup from "./MorningPopup";
import ReminderPopup from "./ReminderPopup";
import ReviewSession from "./ReviewSession";
import SnoozeChips from "./SnoozeChips";
import TaskPopup from "./TaskPopup";
import WelcomePopup from "./WelcomePopup";

export type Mode = "main" | "snoozeChips" | "breakdown" | "celebrating";
type Exit = "fade" | "sink";

const CONFETTI_COLORS = ["#4F6BF5", "#FFC83D", "#2FBF8A", "#B9C6FF"];
/** "Sadece 2 dakika başla": kısa odak. */
const STARTER_MINUTES = 2;

const CHIMES: Record<PopupItem["kind"], ChimeKind> = {
  task: "task",
  reminder: "reminder",
  review: "review",
  focus: "review",
  morning: "task",
  evening: "review",
  welcome: "reminder",
};

function itemKey(p: PopupPayload): string {
  return `${p.item.kind}-${p.nudgeId}`;
}

export default function PopupApp() {
  const { t } = useTranslation();
  const [payload, setPayload] = useState<PopupPayload | null>(null);
  const [mode, setMode] = useState<Mode>("main");
  const [exit, setExit] = useState<Exit>("fade");
  const confettiCanvas = useRef<HTMLCanvasElement>(null);
  // Bir eylem sürerken (kutlama dahil) ikinci tıklama/Esc yok sayılır: çift erteleme veya bitmiş işi erteleme olmaz.
  const busy = useRef(false);
  // Kart değişirken (ör. özetten tekrara geçiş) çıkış animasyonu bitince pencere kapanmasın.
  const visible = useRef(false);
  const [mood, setMood] = useState<Mood>("wave");
  const [arriving, setArriving] = useState(true);
  const moodTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const item = payload?.item ?? null;

  useEffect(() => {
    const show = (p: PopupPayload) => {
      applyTheme(p.theme);
      if (p.soundEnabled) chime(CHIMES[p.item.kind]);
      setArriving(true);
      setMood("idle");
      clearTimeout(moodTimer.current);
      busy.current = false;
      visible.current = true;
      setExit("fade");
      setMode("main");
      setPayload(p);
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
    visible.current = false;
    setExit(how);
    setPayload(null);
  }, []);

  const sound = payload?.soundEnabled ?? false;
  const celebrate = useCallback(
    (holdMs = 700, withConfetti = true) => {
      setMode("celebrating");
      setMood(holdMs > 700 ? "cheer" : "happy");
      if (sound) chime("done");
      if (withConfetti && confettiCanvas.current) {
        const fire = confetti.create(confettiCanvas.current, { resize: true });
        void fire({ particleCount: 40, spread: 70, startVelocity: 28, origin: { x: 0.5, y: 0.55 }, colors: CONFETTI_COLORS, ticks: 120 });
      }
      setTimeout(() => leave("fade"), holdMs);
    },
    [leave, sound],
  );

  /** Bir eylemi tek seferlik çalıştırır; hata olursa kart sessizce kapanır. */
  const once = useCallback(
    async (job: () => Promise<void>) => {
      if (busy.current) return;
      busy.current = true;
      try {
        await job();
      } catch {
        leave("fade");
      }
    },
    [leave],
  );

  const act = (kind: PopupActionKind, snooze?: SnoozeChoice) =>
    once(async () => {
      if (item?.kind !== "task") return;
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
    });

  const reminderAct = useCallback(
    (a: ReminderAction) =>
      once(async () => {
        if (item?.kind !== "reminder") return;
        await popupReminderAction(item.reminder.id, a);
        if (a === "done") celebrate();
        else leave("sink");
      }),
    [item, once, celebrate, leave],
  );

  const saveStep = (step: string, startNow: boolean) =>
    once(async () => {
      if (item?.kind !== "task") return;
      if (step.trim()) await popupSaveFirstStep(item.task.id, step);
      if (startNow) await popupAction(item.task.id, "started", undefined, STARTER_MINUTES);
      leave("fade");
    });

  const focusAnswer = useCallback(
    (a: FocusAnswer) =>
      once(async () => {
        if (item?.kind !== "focus") return;
        await focusCheckin(item.session.id, a);
        if (a === "done" || a === "doneFree") celebrate();
        else leave(a === "stop" ? "sink" : "fade");
      }),
    [item, once, celebrate, leave],
  );

  const ritualLeave = useCallback(
    (a: "later" | "skip") =>
      once(async () => {
        await ritualAnswer(a);
        leave("sink");
      }),
    [once, leave],
  );
  const later = useCallback(() => void ritualLeave("later"), [ritualLeave]);
  const skip = useCallback(() => void ritualLeave("skip"), [ritualLeave]);
  const sink = useCallback(() => leave("sink"), [leave]);
  const fade = useCallback(() => leave("fade"), [leave]);

  const celebrating = mode === "celebrating";
  const label = !item
    ? ""
    : item.kind === "task"
      ? item.task.title
      : item.kind === "reminder"
        ? item.reminder.title
        : t(
            {
              review: "review.kicker",
              focus: "focusPopup.title",
              morning: "ritual.morning.title",
              evening: "ritual.evening.kicker",
              welcome: "welcome.title",
            }[item.kind],
          );

  function content(): ReactNode {
    if (!item) return null;
    switch (item.kind) {
      case "review":
        return (
          <ReviewSession
            cards={item.cards}
            previews={item.previews}
            short={item.short}
            practice={item.practice}
            typed={item.typed}
            finished={celebrating}
            onFinish={() => celebrate(1600)}
            onQuit={sink}
          />
        );
      case "reminder":
        return <ReminderPopup reminder={item.reminder} celebrating={celebrating} onAction={(a) => void reminderAct(a)} />;
      case "focus":
        return (
          <FocusPopup
            session={item.session}
            minutes={item.minutes}
            focusMin={item.focusMin}
            breakMin={item.breakMin}
            celebrating={celebrating}
            onAnswer={(a) => void focusAnswer(a)}
            onLater={sink}
          />
        );
      case "morning":
        return (
          <MorningPopup
            tasks={item.tasks}
            picked={item.picked}
            celebrating={celebrating}
            onSave={(ids) =>
              void once(async () => {
                await ritualMorningSave(ids);
                celebrate(650, false);
              })
            }
            onLater={later}
            onSkip={skip}
          />
        );
      case "evening":
        return (
          <EveningPopup
            done={item.done}
            cards={item.cards}
            focusMin={item.focusMin}
            tasks={item.tasks}
            celebrating={celebrating}
            onSave={(id, step, where) =>
              void once(async () => {
                await ritualEveningSave(id, step, where);
                celebrate(650, false);
              })
            }
            onLater={later}
            onSkip={skip}
          />
        );
      case "welcome":
        return (
          <WelcomePopup
            reminders={item.reminders}
            task={item.task}
            cards={item.cards}
            onClose={fade}
            onStart={(id) =>
              void once(async () => {
                await focusStart(id);
                leave("fade");
              })
            }
            onStudy={() => void once(popupStartReview)}
          />
        );
      case "task":
        return mode === "breakdown" ? (
          <BreakdownPrompt onSave={(s) => void saveStep(s, false)} onStart={(s) => void saveStep(s, true)} onDismiss={sink} />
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
        );
    }
  }

  const exitAnim = exit === "sink" ? { opacity: 0, y: 24 } : { opacity: 0, scale: 0.96 };

  return (
    // pt-12: kartın üstünde Pofu (ve tezahürat yıldızları) için yer; uzun kartlarda kafası kesilmesin.
    <div className="grid h-screen w-screen place-items-center pt-12 pb-2">
      <canvas ref={confettiCanvas} className="pointer-events-none fixed inset-0 h-full w-full" />
      <AnimatePresence
        mode="wait"
        onExitComplete={() => {
          if (!visible.current) void popupClose();
        }}
      >
        {payload && item && (
          <motion.div
            key={itemKey(payload)}
            role="dialog"
            aria-live="polite"
            aria-label={label}
            initial={popupCard.initial}
            animate={popupCard.animate}
            exit={{ ...exitAnim, transition: soft(0.22) }}
            transition={popupCard.transition}
            className="relative w-[420px] rounded-[var(--radius-card)] bg-card p-6 text-ink shadow-[var(--shadow-float)]"
          >
            {payload.mascotEnabled && (
              <motion.div
                className="pointer-events-none absolute -top-11 right-5"
                initial={{ x: 150, opacity: 0 }}
                animate={{ x: 0, opacity: 1 }}
                transition={{ x: { duration: 1.1, ease: [0.3, 0.6, 0.5, 1] }, opacity: { duration: 0.25 } }}
                onAnimationComplete={() => {
                  if (!arriving) return;
                  setArriving(false);
                  setMood((m) => (m === "idle" ? "wave" : m));
                  moodTimer.current = setTimeout(() => setMood((m) => (m === "wave" ? (item.kind === "evening" ? "sleepy" : "idle") : m)), 2400);
                }}
              >
                {/* sağdan sola yürürken yüzü gittiği yöne döner */}
                <div style={{ transform: `scaleX(${arriving ? -1 : 1})` }}>
                  <Pofu mood={mood} size={72} walking={arriving} />
                </div>
              </motion.div>
            )}
            {content()}
            {(item.kind === "task" || item.kind === "reminder" || (item.kind === "review" && !item.practice)) && mode === "main" && (
              <BusyRow
                onPick={(m) =>
                  void once(async () => {
                    await popupBusy(m);
                    leave("sink");
                  })
                }
              />
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
