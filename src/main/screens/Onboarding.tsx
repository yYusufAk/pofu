import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { autostartEnable, profileSave, settingsGet, settingsSave } from "../../shared/api";
import { minToHHMM } from "../../shared/format";
import type { Intensity } from "../../shared/types";
import Pofu from "../../shared/Pofu";
import { useApp } from "../store";

type Option = { label: string; points: number };
type Question = { text: string; options: Option[] };

const QUESTIONS = ["q1", "q2", "q3", "q4", "q5"] as const;
const INTENSITIES: Intensity[] = ["calm", "balanced", "insistent"];

function toMin(v: string): number {
  const [h, m] = v.split(":").map(Number);
  return h * 60 + m;
}

function TimeField({ value, onChange, label }: { value: string; onChange: (v: string) => void; label: string }) {
  return (
    <input
      type="time"
      step={900}
      value={value}
      aria-label={label}
      onChange={(e) => e.target.value && onChange(e.target.value)}
      className="mt-8 w-full rounded-[var(--radius-card)] bg-card px-6 py-5 text-center font-display text-5xl font-extrabold tabular-nums shadow-[var(--shadow-soft)] outline-none focus-visible:ring-2 focus-visible:ring-primary"
    />
  );
}

function Choice({ selected, onClick, children }: { selected: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onClick}
      className={`w-full rounded-2xl px-5 py-4 text-left text-[16px] transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
        selected ? "bg-primary text-on-primary" : "bg-card shadow-[var(--shadow-soft)] hover:bg-soft"
      }`}
    >
      {children}
    </button>
  );
}

export default function Onboarding() {
  const { t } = useTranslation();
  const setProfile = useApp((s) => s.setProfile);
  const existing = useApp((s) => s.profile);
  const setRedoOnboarding = useApp((s) => s.setRedoOnboarding);
  const refresh = useApp((s) => s.refresh);
  const [step, setStep] = useState(0);
  const [wake, setWake] = useState(existing ? minToHHMM(existing.wakeMin) : "07:30");
  const [sleep, setSleep] = useState(existing ? minToHHMM(existing.sleepMin) : "23:30");
  const [answers, setAnswers] = useState<(number | null)[]>([null, null, null, null, null]);
  const currentIntensity = useApp((s) => s.settings?.intensity);
  const [intensity, setIntensity] = useState<Intensity>(currentIntensity ?? "insistent");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const total = 4 + QUESTIONS.length;
  const qIndex = step - 3;
  const isQuestion = qIndex >= 0 && qIndex < QUESTIONS.length;
  const isLast = step === total - 1;
  const sameTimes = step === 2 && toMin(wake) === toMin(sleep);
  const canNext = (!isQuestion || answers[qIndex] !== null) && !sameTimes;

  async function finish() {
    setSaving(true);
    setError(null);
    try {
      const profile = await profileSave({
        wakeMin: toMin(wake),
        sleepMin: toMin(sleep),
        rmeqAnswers: answers.map((a) => a ?? 0) as [number, number, number, number, number],
      });
      // Önceki ayarlar korunur; onboarding sadece yoğunluğu belirler.
      // Otomatik başlatma sadece ilk kurulumda açılır (sonradan kapattıysa yeniden açılmaz).
      const current = await settingsGet();
      await settingsSave({ ...current, intensity });
      if (!existing) await autostartEnable().catch(() => undefined);
      setProfile(profile);
      setRedoOnboarding(false);
      await refresh();
    } catch {
      setError(t("onboarding.saveError"));
    } finally {
      setSaving(false);
    }
  }

  function next() {
    if (isLast) void finish();
    else setStep(step + 1);
  }

  let body: React.ReactNode;
  if (step === 0) {
    body = (
      <>
        <Pofu mood="wave" size={150} className="mx-auto mb-6" />
        <h1 className="text-center text-[34px] font-extrabold">{t("onboarding.welcome")}</h1>
        <p className="mt-3 text-center text-lg text-muted">{t("onboarding.welcomeBody")}</p>
      </>
    );
  } else if (step === 1) {
    body = (
      <>
        <h1 className="text-[28px] font-extrabold">{t("onboarding.wake")}</h1>
        <TimeField value={wake} onChange={setWake} label={t("onboarding.wake")} />
      </>
    );
  } else if (step === 2) {
    body = (
      <>
        <h1 className="text-[28px] font-extrabold">{t("onboarding.sleep")}</h1>
        <TimeField value={sleep} onChange={setSleep} label={t("onboarding.sleep")} />
        {sameTimes && (
          <p role="alert" className="mt-3 text-sm text-danger">
            {t("onboarding.sameTimes")}
          </p>
        )}
      </>
    );
  } else if (isQuestion) {
    const q = t(`onboarding.rmeq.${QUESTIONS[qIndex]}`, { returnObjects: true }) as Question;
    body = (
      <>
        {qIndex === 0 && <p className="mb-4 text-muted">{t("onboarding.rmeqIntro")}</p>}
        <h1 className="text-[26px] font-extrabold leading-snug">{q.text}</h1>
        <div role="radiogroup" aria-label={q.text} className="mt-6 flex flex-col gap-2">
          {q.options.map((o) => (
            <Choice
              key={o.label}
              selected={answers[qIndex] === o.points}
              onClick={() => {
                const copy = [...answers];
                copy[qIndex] = o.points;
                setAnswers(copy);
                setTimeout(() => setStep((s) => s + 1), 180);
              }}
            >
              {o.label}
            </Choice>
          ))}
        </div>
      </>
    );
  } else {
    body = (
      <>
        <h1 className="text-[28px] font-extrabold">{t("onboarding.intensity")}</h1>
        <div role="radiogroup" aria-label={t("onboarding.intensity")} className="mt-6 flex flex-col gap-2">
          {INTENSITIES.map((i) => (
            <Choice key={i} selected={intensity === i} onClick={() => setIntensity(i)}>
              <span className="block font-semibold">{t(`onboarding.${i}`)}</span>
              <span className={`text-sm ${intensity === i ? "text-on-primary/85" : "text-muted"}`}>{t(`onboarding.${i}Body`)}</span>
            </Choice>
          ))}
        </div>
      </>
    );
  }

  return (
    <div className="flex h-screen flex-col items-center justify-center px-8">
      <div className="w-full max-w-[460px]">
        <div className="mb-10 h-1.5 overflow-hidden rounded-full bg-line" aria-hidden="true">
          <motion.div className="h-full rounded-full bg-primary" animate={{ width: `${((step + 1) / total) * 100}%` }} />
        </div>
        <AnimatePresence mode="wait">
          <motion.div
            key={step}
            initial={{ opacity: 0, x: 24 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -24 }}
            transition={{ duration: 0.22, ease: "easeOut" }}
          >
            {body}
          </motion.div>
        </AnimatePresence>
        {error && (
          <p role="alert" className="mt-6 text-sm text-danger">
            {error}
          </p>
        )}
        <div className="mt-10 flex items-center justify-between">
          {step > 0 ? (
            <button type="button" onClick={() => setStep(step - 1)} className="rounded-full px-4 py-2 text-muted hover:text-ink">
              {t("onboarding.back")}
            </button>
          ) : existing ? (
            <button type="button" onClick={() => setRedoOnboarding(false)} className="rounded-full px-4 py-2 text-muted hover:text-ink">
              {t("onboarding.cancel")}
            </button>
          ) : (
            <span />
          )}
          {!isQuestion && (
            <button
              type="button"
              disabled={!canNext || saving}
              onClick={next}
              className="rounded-full bg-primary px-7 py-3 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-50"
            >
              {isLast ? t("onboarding.start") : t("onboarding.next")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
