import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import type { FocusAnswer, FocusSession } from "../shared/types";
import { enterStartsTask } from "./keys";

interface Props {
  session: FocusSession;
  minutes: number;
  focusMin: number;
  breakMin: number;
  celebrating: boolean;
  onAnswer: (a: FocusAnswer) => void;
  /** Cevaplamadan kapat: birkaç dakika sonra yeniden sorulur. */
  onLater: () => void;
}

const big = "flex-1 rounded-full py-3 font-semibold transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40";

/** Odak ya da mola süresi dolunca: "Nasıl gitti?" */
export default function FocusPopup({ session, minutes, focusMin, breakMin, celebrating, onAnswer, onLater }: Props) {
  const { t } = useTranslation();
  const rest = session.phase === "break";
  // "Sadece 2 dakika" ile başlandıysa: başlamak zaten başarı, devam önerilir.
  const starter = !rest && session.plannedSecs > 0 && session.plannedSecs <= 120;

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (celebrating) return;
      if (e.key === "Escape") onLater();
      if (enterStartsTask(e.key, e.target)) onAnswer("continue");
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onAnswer, onLater, celebrating]);

  const kicker = rest ? t("focus.breakOver") : starter ? t("focusPopup.started") : t("focus.over");
  const title = rest ? t("focusPopup.breakTitle") : starter ? t("focusPopup.starterTitle") : t("focusPopup.title");
  const sub = rest || starter ? session.title : t("focusPopup.sub", { title: session.title, count: Math.max(1, minutes) });

  return (
    <div>
      <p className="font-display text-[15px] font-bold text-primary-strong">{celebrating ? t("popup.great") : kicker}</p>
      <h1 className="mt-1 text-[24px] font-extrabold leading-tight">{title}</h1>
      <p className="mt-2 line-clamp-2 break-words text-[15px] text-muted">{sub}</p>
      <div className="mt-6 flex gap-2">
        <button type="button" disabled={celebrating} onClick={() => onAnswer("continue")} className={`${big} bg-primary text-on-primary`}>
          {focusMin > 0 ? t("focusPopup.continueMin", { n: focusMin }) : t("focusPopup.continue")}
        </button>
        {!rest && (
          <button type="button" disabled={celebrating} onClick={() => onAnswer("done")} className={`${big} bg-success text-on-success`}>
            {t("focusPopup.done")}
          </button>
        )}
      </div>
      <div className="mt-2 flex gap-2">
        {!rest && !starter && (
          <button type="button" disabled={celebrating} onClick={() => onAnswer("break")} className="flex-1 rounded-full bg-soft py-2.5 text-sm font-medium hover:bg-line">
            {t("focusPopup.break", { n: breakMin })}
          </button>
        )}
        {!rest && session.taskId && (
          <button type="button" disabled={celebrating} onClick={() => onAnswer("doneFree")} className="flex-1 rounded-full bg-soft py-2.5 text-sm font-medium hover:bg-line">
            {t("focusPopup.doneFree")}
          </button>
        )}
        <button type="button" disabled={celebrating} onClick={() => onAnswer("stop")} className="flex-1 rounded-full bg-soft py-2.5 text-sm font-medium hover:bg-line">
          {t("focusPopup.stop")}
        </button>
      </div>
    </div>
  );
}
