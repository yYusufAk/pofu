import { useTranslation } from "react-i18next";
import CloudMark from "./CloudMark";
import Icon, { type IconName } from "./Icon";

const items: { key: IconName; active: boolean }[] = [
  { key: "today", active: true },
  { key: "memory", active: false },
  { key: "reminders", active: false },
  { key: "progress", active: false },
];

export default function Nav() {
  const { t } = useTranslation();
  return (
    <nav className="flex w-16 shrink-0 flex-col items-center gap-2 py-6" aria-label="Gezinme">
      <CloudMark className="mb-6 h-8 w-11" />
      {items.map(({ key, active }) => (
        <button
          key={key}
          type="button"
          disabled={!active}
          aria-current={active ? "page" : undefined}
          title={active ? t(`nav.${key}`) : `${t(`nav.${key}`)} (${t("nav.soon")})`}
          className={`grid h-11 w-11 place-items-center rounded-2xl transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
            active ? "bg-card text-ink shadow-[var(--shadow-soft)]" : "text-muted/60 cursor-not-allowed"
          }`}
        >
          <Icon name={key} />
          <span className="sr-only">{t(`nav.${key}`)}</span>
        </button>
      ))}
      <div className="flex-1" />
      <button
        type="button"
        disabled
        title={`${t("nav.settings")} (${t("nav.soon")})`}
        className="grid h-11 w-11 cursor-not-allowed place-items-center rounded-2xl text-muted/60"
      >
        <Icon name="settings" />
        <span className="sr-only">{t("nav.settings")}</span>
      </button>
    </nav>
  );
}
