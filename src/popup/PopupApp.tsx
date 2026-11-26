import confetti from "canvas-confetti";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { onPopupShow, popupAction, popupClose, popupCurrent, popupSaveFirstStep } from "../shared/api";
import type { PopupActionKind, SnoozeChoice, Task } from "../shared/types";
import BreakdownPrompt from "./BreakdownPrompt";
import SnoozeChips from "./SnoozeChips";
import TaskPopup from "./TaskPopup";

export type Mode = "task" | "snoozeChips" | "breakdown" | "celebrating";
type Exit = "fade" | "sink";

export default function PopupApp() {
  const [task, setTask] = useState<Task | null>(null);
  const [mode, setMode] = useState<Mode>("task");
  const [exit, setExit] = useState<Exit>("fade");
  const reduce = useReducedMotion();
  const confettiCanvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const show = (t: Task) => {
      setExit("fade");
      setMode("task");
      setTask(t);
    };
    const un = onPopupShow((p) => show(p.task));
    // İçerik alınamazsa (görev silindi vb.) görünmez pencere ekranda kalmasın.
    void popupCurrent()
      .then((p) => (p ? show(p.task) : undefined))
      .catch(() => void popupClose());
    return () => void un.then((f) => f());
  }, []);

  function leave(how: Exit = "fade") {
    setExit(how);
    setTask(null);
  }

  async function act(kind: PopupActionKind, snooze?: SnoozeChoice) {
    if (!task) return;
    try {
      const out = await popupAction(task.id, kind, snooze);
      if (kind === "done") {
        setMode("celebrating");
        if (!reduce && confettiCanvas.current) {
          const fire = confetti.create(confettiCanvas.current, { resize: true });
          void fire({ particleCount: 40, spread: 70, startVelocity: 28, origin: { x: 0.5, y: 0.55 }, colors: ["#F4A383", "#8DB596", "#F8C9B3", "#FBE3D6"], ticks: 120 });
        }
        setTimeout(() => leave("fade"), 700);
      } else if (kind === "snooze" && out.offerBreakdown) {
        setMode("breakdown");
      } else {
        leave(kind === "snooze" || kind === "notToday" ? "sink" : "fade");
      }
    } catch {
      leave("fade");
    }
  }

  async function saveStep(step: string, startNow: boolean) {
    if (!task) return;
    try {
      if (step.trim()) await popupSaveFirstStep(task.id, step);
      if (startNow) await popupAction(task.id, "started");
    } finally {
      leave("fade");
    }
  }

  const exitAnim = reduce ? { opacity: 0 } : exit === "sink" ? { opacity: 0, y: 24 } : { opacity: 0, scale: 0.96 };

  return (
    <div className="grid h-screen w-screen place-items-center">
      <canvas ref={confettiCanvas} className="pointer-events-none fixed inset-0 h-full w-full" />
      <AnimatePresence onExitComplete={() => void popupClose()}>
        {task && (
          <motion.div
            key={task.id + task.updatedAt}
            role="dialog"
            aria-live="polite"
            aria-label={task.title}
            initial={reduce ? { opacity: 0 } : { opacity: 0, scale: 0.92, y: 12 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ ...exitAnim, transition: { duration: 0.18 } }}
            transition={{ type: "spring", stiffness: 260, damping: 22 }}
            className="w-[420px] rounded-[var(--radius-card)] bg-card p-6 text-ink shadow-[var(--shadow-lift)]"
          >
            {mode === "breakdown" ? (
              <BreakdownPrompt onSave={(s) => void saveStep(s, false)} onStart={(s) => void saveStep(s, true)} onDismiss={() => leave("sink")} />
            ) : (
              <TaskPopup
                task={task}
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
