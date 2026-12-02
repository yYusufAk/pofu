import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { focusStart, muteClear, muteSet } from "../../shared/api";
import { soft } from "../../shared/motion";
import { formatNext } from "../../shared/rules";
import { useApp } from "../store";

const MINUTES = [30, 60, 120, 240];
const chip = "h-9 rounded-full bg-soft px-4 text-sm font-medium transition-colors hover:bg-line focus-visible:outline-2 focus-visible:outline-primary";

/** Bugün ekranı: "Müsait değilim" düğmesi ya da ne zamana kadar sessiz olduğu. */
export default function Availability() {
  const { t } = useTranslation();
  const { availability, refresh } = useApp();
  const focusing = useApp((s) => s.focus !== null);
  const [open, setOpen] = useState(false);
  const [until, setUntil] = useState("");
  const muted = availability?.until ?? null;

  async function run(job: Promise<unknown>) {
    setOpen(false);
    await job.catch(() => undefined);
    await refresh();
  }

  return (
    <div className="mt-5">
      {muted ? (
        <div role="status" className="flex items-center justify-between gap-4 rounded-2xl bg-card px-4 py-2.5 shadow-[var(--shadow-soft)]">
          <p className="min-w-0 text-[15px]">
            <span className="font-semibold">{t(availability?.source === "schedule" ? "availability.busyNow" : "availability.muted")}</span>
            <span className="text-muted"> · {t("availability.ends", { when: formatNext(muted, new Date()) })}</span>
          </p>
          <button type="button" onClick={() => void run(muteClear())} className="shrink-0 rounded-full bg-soft px-4 py-1.5 text-sm font-medium hover:bg-line">
            {t("availability.available")}
          </button>
        </div>
      ) : (
        <div className="flex flex-wrap gap-2">
          {!focusing && (
            <button type="button" onClick={() => void focusStart(null, 0).catch(() => undefined)} className="rounded-full px-3 py-1.5 text-sm text-muted ring-1 ring-line transition-colors hover:text-ink focus-visible:outline-2 focus-visible:outline-primary">
              {t("availability.free")}
            </button>
          )}
          <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="rounded-full px-3 py-1.5 text-sm text-muted ring-1 ring-line transition-colors hover:text-ink focus-visible:outline-2 focus-visible:outline-primary">
            {t("availability.button")}
          </button>
        </div>
      )}
      <AnimatePresence initial={false}>
        {open && !muted && (
          <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={soft(0.24)} className="overflow-hidden">
            <div className="flex flex-wrap items-center gap-2 pt-3">
              {MINUTES.map((m) => (
                <button key={m} type="button" onClick={() => void run(muteSet(m))} className={chip}>
                  {m < 60 ? t("availability.minutes", { n: m }) : t("availability.hours", { n: m / 60 })}
                </button>
              ))}
              <button type="button" onClick={() => void run(muteSet())} className={chip}>
                {t("availability.today")}
              </button>
              <form
                className="flex items-center gap-2"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!until) return;
                  const [h, m] = until.split(":").map(Number);
                  void run(muteSet(undefined, h * 60 + m));
                }}
              >
                <label className="flex items-center gap-2 text-sm text-muted">
                  {t("availability.until")}
                  <input
                    type="time"
                    value={until}
                    onChange={(e) => setUntil(e.target.value)}
                    className="rounded-xl bg-soft px-3 py-1.5 text-[15px] text-ink tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  />
                </label>
                <button type="submit" disabled={!until} className={`${chip} disabled:opacity-40`}>
                  {t("availability.ok")}
                </button>
              </form>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
