import { motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

interface Props {
  onSave: (step: string) => void;
  onStart: (step: string) => void;
  onDismiss: () => void;
}

export default function BreakdownPrompt({ onSave, onStart, onDismiss }: Props) {
  const { t } = useTranslation();
  const [step, setStep] = useState("");

  return (
    <motion.div initial={{ opacity: 0, x: 16 }} animate={{ opacity: 1, x: 0 }} transition={{ duration: 0.2 }}>
      <h1 className="text-[22px] font-extrabold leading-tight">{t("popup.breakdownTitle")}</h1>
      <p className="mt-1 text-[15px] text-muted">{t("popup.breakdownBody")}</p>
      <input
        autoFocus
        value={step}
        maxLength={200}
        onChange={(e) => setStep(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && step.trim() && onSave(step)}
        placeholder={t("popup.breakdownPlaceholder")}
        aria-label={t("popup.breakdownBody")}
        className="mt-4 w-full rounded-2xl bg-soft px-4 py-3 outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
      />
      <div className="mt-4 flex gap-2">
        <button
          type="button"
          onClick={() => onStart(step)}
          className="flex-1 rounded-full bg-primary py-3 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98]"
        >
          {t("popup.twoMinutes")}
        </button>
        <button
          type="button"
          disabled={!step.trim()}
          onClick={() => onSave(step)}
          className="rounded-full bg-soft px-5 py-3 font-semibold hover:bg-line disabled:opacity-40"
        >
          {t("popup.save")}
        </button>
      </div>
      <button type="button" onClick={onDismiss} className="mx-auto mt-3 block rounded-full px-4 py-1.5 text-sm text-muted hover:text-ink">
        {t("popup.notNow")}
      </button>
    </motion.div>
  );
}
