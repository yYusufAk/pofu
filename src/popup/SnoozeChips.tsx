import { motion } from "motion/react";
import { useTranslation } from "react-i18next";
import type { SnoozeChoice } from "../shared/types";

const choices: SnoozeChoice[] = ["min10", "min30", "evening", "tomorrowPeak"];

export default function SnoozeChips({ onPick }: { onPick: (c: SnoozeChoice) => void }) {
  const { t } = useTranslation();
  return (
    <motion.div
      initial={{ opacity: 0, height: 0 }}
      animate={{ opacity: 1, height: "auto" }}
      className="mt-3 flex flex-wrap justify-center gap-2 overflow-hidden"
    >
      {choices.map((c) => (
        <button key={c} type="button" onClick={() => onPick(c)} className="rounded-full bg-soft px-4 py-2 text-sm hover:bg-line">
          {t(`popup.${c}`)}
        </button>
      ))}
    </motion.div>
  );
}
