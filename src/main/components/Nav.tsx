import { useTranslation } from "react-i18next";
import { type Screen, useApp } from "../store";
import CloudMark from "./CloudMark";
import Icon, { type IconName } from "./Icon";

const items: { key: IconName; screen: Screen | null }[] = [
  { key: "today", screen: "today" },
  { key: "reminders", screen: "reminders" },
  { key: "memory", screen: "memory" },
  { key: "progress", screen: "progress" },
];

export default function Nav() {
  const { t } = useTranslation();
  const { screen, setScreen } = useApp();
  return (
    <nav className="flex w-16 shrink-0 flex-col items-center gap-2 py-6" aria-label="Gezinme">
      <CloudMark className="mb-6 h-8 w-11" />
      {items.map(({ key, screen: target }) => {
        const current = target === screen;
        return (
          <button
            key={key}
            type="button"
            disabled={!target}
            aria-current={current ? "page" : undefined}
            onClick={() => target && setScreen(target)}
            title={target ? t(`nav.${key}`) : `${t(`nav.${key}`)} (${t("nav.soon")})`}
            className={`grid h-11 w-11 place-items-center rounded-2xl transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
              current
                ? "bg-card text-primary shadow-[var(--shadow-soft)]"
                : target
                  ? "text-muted hover:bg-card/60 hover:text-ink"
                  : "cursor-not-allowed text-muted/50"
            }`}
          >
            <Icon name={key} />
            <span className="sr-only">{t(`nav.${key}`)}</span>
          </button>
        );
      })}
      <div className="flex-1" />
      <button
        type="button"
        aria-current={screen === "settings" ? "page" : undefined}
        onClick={() => setScreen("settings")}
        title={t("nav.settings")}
        className={`grid h-11 w-11 place-items-center rounded-2xl transition-colors focus-visible:outline-2 focus-visible:outline-primary ${
          screen === "settings" ? "bg-card text-primary shadow-[var(--shadow-soft)]" : "text-muted hover:bg-card/60 hover:text-ink"
        }`}
      >
        <Icon name="settings" />
        <span className="sr-only">{t("nav.settings")}</span>
      </button>
    </nav>
  );
}
