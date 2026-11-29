import { useState } from "react";
import { useTranslation } from "react-i18next";

/** Pop-up'ın altındaki "Müsait değilim": süre seçince susar. `undefined` = bugün boyunca. */
export default function BusyRow({ onPick }: { onPick: (minutes?: number) => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const options: [string, number | undefined][] = [
    [t("availability.minutes", { n: 30 }), 30],
    [t("availability.hours", { n: 1 }), 60],
    [t("availability.hours", { n: 2 }), 120],
    [t("availability.today"), undefined],
  ];
  return (
    <div className="mt-3 flex min-h-8 flex-wrap items-center justify-center gap-1 border-t border-line pt-2">
      {open ? (
        <>
          <span className="w-full text-center text-xs text-muted">{t("availability.howLong")}</span>
          {options.map(([label, m]) => (
            <button key={label} type="button" onClick={() => onPick(m)} className="rounded-full bg-soft px-3 py-1 text-sm hover:bg-line">
              {label}
            </button>
          ))}
        </>
      ) : (
        <button type="button" onClick={() => setOpen(true)} className="rounded-full px-3 py-1 text-sm text-muted hover:text-ink">
          {t("availability.button")}
        </button>
      )}
    </div>
  );
}
