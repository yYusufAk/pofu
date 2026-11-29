import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { autostartDisable, autostartEnable, autostartIsEnabled, learnReset, profileSetTimes, settingsSave } from "../../shared/api";
import { minToHHMM } from "../../shared/format";
import { chime } from "../../shared/sound";
import type { Intensity, Settings, Theme } from "../../shared/types";
import BackupSection from "../components/BackupSection";
import BusyWeek from "../components/BusyWeek";
import { useApp } from "../store";

const toMin = (v: string) => {
  const [h, m] = v.split(":").map(Number);
  return h * 60 + m;
};

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-6 rounded-[var(--radius-card)] bg-card p-5 shadow-[var(--shadow-soft)]">
      <h2 className="mb-4 text-[17px] font-bold">{title}</h2>
      <div className="space-y-4">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-6">
      <div className="min-w-0">
        <p className="text-[15px]">{label}</p>
        {hint && <p className="text-sm text-muted">{hint}</p>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

function Toggle({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      onClick={() => onChange(!on)}
      className={`relative h-7 w-12 rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary ${on ? "bg-primary" : "bg-line"}`}
    >
      <motion.span className="absolute top-1 h-5 w-5 rounded-full bg-card shadow" animate={{ left: on ? 24 : 4 }} transition={{ type: "spring", stiffness: 500, damping: 32 }} />
    </button>
  );
}

function Segments<T extends string>({ value, options, onChange, label }: { value: T; options: [T, string][]; onChange: (v: T) => void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="flex gap-1 rounded-2xl bg-soft p-1">
      {options.map(([v, text]) => (
        <button
          key={v}
          type="button"
          role="radio"
          aria-checked={value === v}
          onClick={() => onChange(v)}
          className={`rounded-xl px-3 py-1.5 text-sm transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
            value === v ? "bg-card font-semibold shadow-[var(--shadow-soft)]" : "text-muted hover:text-ink"
          }`}
        >
          {text}
        </button>
      ))}
    </div>
  );
}

const field = "rounded-xl bg-soft px-3 py-2 text-[15px] tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-primary";

const FOCUS_MINUTES = [15, 25, 45, 0];
const BREAK_MINUTES = [5, 10, 15];

export default function SettingsScreen() {
  const { t } = useTranslation();
  const { settings, profile, setSettings, setProfile, setRedoOnboarding, refresh, beginSettingsSave, endSettingsSave } = useApp();
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [saved, setSaved] = useState(false);
  const [timeError, setTimeError] = useState(false);
  const [timesKey, setTimesKey] = useState(0);
  const savedTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    void autostartIsEnabled().then(setAutostart).catch(() => setAutostart(null));
  }, []);

  function flash() {
    setSaved(true);
    clearTimeout(savedTimer.current);
    savedTimer.current = setTimeout(() => setSaved(false), 1400);
  }

  async function update(patch: Partial<Settings>) {
    if (!settings) return;
    const prev = settings;
    const next = { ...settings, ...patch };
    setSettings(next);
    beginSettingsSave();
    try {
      await settingsSave(next);
      flash();
    } catch {
      setSettings(prev);
    } finally {
      endSettingsSave();
    }
  }

  async function setTimes(wake: string, sleep: string) {
    if (!profile) return;
    const w = toMin(wake);
    const s = toMin(sleep);
    if (w === profile.wakeMin && s === profile.sleepMin) return;
    if (w === s) {
      setTimeError(true);
      setTimesKey((k) => k + 1); // geçersiz değeri kayıtlı saate geri döndür
      return;
    }
    setTimeError(false);
    try {
      setProfile(await profileSetTimes(w, s));
      await refresh();
      flash();
    } catch {
      setTimesKey((k) => k + 1);
    }
  }

  if (!settings || !profile) return null;
  const intensities: [Intensity, string][] = (["calm", "balanced", "insistent"] as Intensity[]).map((i) => [i, t(`onboarding.${i}`)]);
  const themes: [Theme, string][] = (["system", "light", "dark"] as Theme[]).map((th) => [th, t(`settings.feel.themes.${th}`)]);

  return (
    <div className="mx-auto max-w-[680px] px-8 pb-16 pt-8">
      <header className="flex items-end justify-between">
        <div>
          <h1 className="text-[30px] font-extrabold leading-tight">{t("settings.title")}</h1>
          <p className="mt-1 text-muted">{t("settings.subtitle")}</p>
        </div>
        <AnimatePresence>
          {saved && (
            <motion.span role="status" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} className="text-sm font-semibold text-success">
              ✓ {t("settings.saved")}
            </motion.span>
          )}
        </AnimatePresence>
      </header>

      <Section title={t("settings.day.title")}>
        <Row label={`${t("settings.day.wake")} / ${t("settings.day.sleep")}`} hint={timeError ? t("settings.day.sameTimes") : undefined}>
          <span key={timesKey} className="flex items-center gap-2">
            <input
              type="time"
              step={900}
              defaultValue={minToHHMM(profile.wakeMin)}
              aria-label={t("settings.day.wake")}
              onBlur={(e) => e.target.value && void setTimes(e.target.value, minToHHMM(profile.sleepMin))}
              className={field}
            />
            <span className="text-muted">–</span>
            <input
              type="time"
              step={900}
              defaultValue={minToHHMM(profile.sleepMin)}
              aria-label={t("settings.day.sleep")}
              onBlur={(e) => e.target.value && void setTimes(minToHHMM(profile.wakeMin), e.target.value)}
              className={field}
            />
          </span>
        </Row>
        <Row label={t("settings.day.retake")} hint={t("settings.day.retakeHint")}>
          <button type="button" onClick={() => setRedoOnboarding(true)} className="rounded-full bg-soft px-4 py-2 text-sm font-medium hover:bg-line">
            {t("settings.day.retakeButton")}
          </button>
        </Row>
        <Row label={t("settings.day.learn")} hint={t("settings.day.learnHint")}>
          <Toggle on={settings.learnHours} onChange={(learnHours) => void update({ learnHours })} label={t("settings.day.learn")} />
        </Row>
        {settings.learnHours && (
          <Row
            label={t("settings.day.learned")}
            hint={profile.learnedShiftMin === 0 ? t("settings.day.learnedNone") : t(profile.learnedShiftMin > 0 ? "settings.day.learnedLater" : "settings.day.learnedEarlier", { count: Math.abs(profile.learnedShiftMin) })}
          >
            <button type="button" onClick={() => void learnReset().then(() => refresh(true)).then(flash)} className="rounded-full bg-soft px-4 py-2 text-sm font-medium hover:bg-line">
              {t("settings.day.learnReset")}
            </button>
          </Row>
        )}
      </Section>

      <Section title={t("settings.busy.title")}>
        <BusyWeek ranges={settings.busy} onChange={(busy) => void update({ busy })} />
      </Section>

      <Section title={t("settings.reminding.title")}>
        <Row label={t("settings.reminding.intensity")}>
          <Segments value={settings.intensity} options={intensities} onChange={(intensity) => void update({ intensity })} label={t("settings.reminding.intensity")} />
        </Row>
      </Section>

      <Section title={t("settings.focus.title")}>
        <Row label={t("settings.focus.length")} hint={settings.focusMin === 0 ? t("settings.focus.freeHint") : undefined}>
          <Segments
            value={String(settings.focusMin)}
            options={FOCUS_MINUTES.map((m) => [String(m), m === 0 ? t("settings.focus.free") : t("settings.focus.minutes", { n: m })])}
            onChange={(v) => void update({ focusMin: Number(v) })}
            label={t("settings.focus.length")}
          />
        </Row>
        <Row label={t("settings.focus.break")}>
          <Segments
            value={String(settings.breakMin)}
            options={BREAK_MINUTES.map((m) => [String(m), t("settings.focus.minutes", { n: m })])}
            onChange={(v) => void update({ breakMin: Number(v) })}
            label={t("settings.focus.break")}
          />
        </Row>
        <Row label={t("settings.focus.onStart")} hint={t("settings.focus.onStartHint")}>
          <Toggle on={settings.focusOnStart} onChange={(focusOnStart) => void update({ focusOnStart })} label={t("settings.focus.onStart")} />
        </Row>
      </Section>

      <Section title={t("settings.flow.title")}>
        <Row label={t("settings.flow.morning")} hint={t("settings.flow.morningHint")}>
          <Toggle on={settings.morningPlan} onChange={(morningPlan) => void update({ morningPlan })} label={t("settings.flow.morning")} />
        </Row>
        <Row label={t("settings.flow.evening")} hint={t("settings.flow.eveningHint")}>
          <Toggle on={settings.eveningClose} onChange={(eveningClose) => void update({ eveningClose })} label={t("settings.flow.evening")} />
        </Row>
        <Row label={t("settings.flow.welcome")} hint={t("settings.flow.welcomeHint")}>
          <Toggle on={settings.welcomeSummary} onChange={(welcomeSummary) => void update({ welcomeSummary })} label={t("settings.flow.welcome")} />
        </Row>
      </Section>

      <Section title={t("settings.memory.title")}>
        <Row label={t("settings.memory.newPerDay")}>
          <span className="flex items-center gap-3">
            <input
              type="range"
              min={5}
              max={50}
              step={5}
              value={settings.newPerDay}
              aria-label={t("settings.memory.newPerDay")}
              onChange={(e) => void update({ newPerDay: Number(e.target.value) })}
              className="w-36 accent-[var(--color-primary)]"
            />
            <span className="w-8 text-right font-display text-lg font-bold tabular-nums">{settings.newPerDay}</span>
          </span>
        </Row>
        <Row label={t("settings.memory.typed")} hint={t("settings.memory.typedHint")}>
          <Toggle on={settings.typedAnswers} onChange={(typedAnswers) => void update({ typedAnswers })} label={t("settings.memory.typed")} />
        </Row>
      </Section>

      <Section title={t("settings.feel.title")}>
        <Row label={t("settings.feel.theme")}>
          <Segments value={settings.theme} options={themes} onChange={(theme) => void update({ theme })} label={t("settings.feel.theme")} />
        </Row>
        <Row label={t("settings.feel.mascot")}>
          <Toggle on={settings.mascotEnabled} onChange={(mascotEnabled) => void update({ mascotEnabled })} label={t("settings.feel.mascot")} />
        </Row>
        <Row label={t("settings.feel.sound")}>
          <span className="flex items-center gap-3">
            <button type="button" onClick={() => chime("reminder")} className="rounded-full px-3 py-1.5 text-sm text-primary hover:bg-soft">
              {t("settings.feel.tryChime")}
            </button>
            <Toggle on={settings.soundEnabled} onChange={(soundEnabled) => void update({ soundEnabled })} label={t("settings.feel.sound")} />
          </span>
        </Row>
      </Section>

      <Section title={t("settings.backup.title")}>
        <BackupSection />
      </Section>

      <Section title={t("settings.system.title")}>
        <Row label={t("settings.system.autostart")} hint={t("settings.system.autostartHint")}>
          {autostart !== null && (
            <Toggle
              on={autostart}
              label={t("settings.system.autostart")}
              onChange={(on) => {
                setAutostart(on);
                void (on ? autostartEnable() : autostartDisable()).then(flash, () => setAutostart(!on));
              }}
            />
          )}
        </Row>
        <Row label={t("settings.system.shortcut")}>
          <kbd className="rounded-lg bg-soft px-2.5 py-1 font-sans text-sm">Ctrl + Alt + Space</kbd>
        </Row>
        <Row label={t("settings.system.version")}>
          <span className="text-sm text-muted tabular-nums">{__APP_VERSION__}</span>
        </Row>
      </Section>
    </div>
  );
}
