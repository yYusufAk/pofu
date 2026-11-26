import { useTranslation } from "react-i18next";
import { minToHHMM } from "../../shared/format";
import type { DayMap, Window } from "../../shared/types";

const fill: Record<Window, string> = {
  warmUp: "color-mix(in srgb, var(--color-primary) 32%, var(--color-bg))",
  peak: "var(--color-primary)",
  neutral: "var(--color-line)",
  dip: "color-mix(in srgb, var(--color-success) 40%, var(--color-bg))",
  secondWind: "color-mix(in srgb, var(--color-primary) 60%, var(--color-bg))",
  windDown: "color-mix(in srgb, var(--color-muted) 28%, var(--color-bg))",
  quiet: "var(--color-line)",
};

export default function DayStrip({ map }: { map: DayMap }) {
  const { t } = useTranslation();
  const total = map.spans.at(-1)?.end ?? 1;
  const awake = map.current !== "quiet";
  const pos = Math.min(map.minutesSinceWake / total, 1) * 100;
  const peak = map.spans.find((s) => s.window === "peak");

  return (
    <section aria-label={t(`window.${map.current}`)} className="mt-8">
      <div className="mb-3 flex items-baseline justify-between">
        <p className="font-display text-[17px] font-bold">{t(`window.${map.current}`)}</p>
        {peak && (
          <p className="text-sm text-muted">
            {t("window.peak").replace(" ☀", "")}: {minToHHMM(map.wakeMin + peak.start)}–{minToHHMM(map.wakeMin + peak.end)}
          </p>
        )}
      </div>
      <div className="relative h-4">
        <div className="flex h-full gap-[3px] overflow-hidden rounded-full">
          {map.spans.map((s) => (
            <div
              key={`${s.window}-${s.start}`}
              title={`${t(`window.${s.window}`)} ${minToHHMM(map.wakeMin + s.start)}–${minToHHMM(map.wakeMin + s.end)}`}
              style={{ flexGrow: s.end - s.start, background: fill[s.window] }}
            />
          ))}
        </div>
        {awake && (
          <div
            className="absolute top-1/2 h-6 w-6 -translate-x-1/2 -translate-y-1/2 rounded-full border-[3px] border-card bg-sun shadow-[0_0_0_4px_color-mix(in_srgb,var(--color-sun)_30%,transparent)]"
            style={{ left: `${pos}%` }}
            aria-hidden="true"
          />
        )}
      </div>
      <div className="mt-2 flex justify-between text-xs text-muted tabular-nums">
        <span>{minToHHMM(map.wakeMin)}</span>
        <span>{minToHHMM(map.wakeMin + total)}</span>
      </div>
    </section>
  );
}
