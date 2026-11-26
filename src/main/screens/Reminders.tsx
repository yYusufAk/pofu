import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { onRemindersChanged, reminderCreate } from "../../shared/api";
import ReminderItem from "../components/ReminderItem";
import RuleBuilder from "../components/RuleBuilder";
import { useApp } from "../store";

export default function Reminders() {
  const { t } = useTranslation();
  const { reminders, refreshReminders } = useApp();
  const [building, setBuilding] = useState(false);

  useEffect(() => {
    void refreshReminders();
    const un = onRemindersChanged(() => void refreshReminders());
    const tick = setInterval(() => void refreshReminders(), 60_000);
    return () => {
      void un.then((f) => f());
      clearInterval(tick);
    };
  }, [refreshReminders]);

  return (
    <div className="mx-auto max-w-[720px] px-8 pb-16 pt-12">
      <header className="flex items-end justify-between gap-4">
        <div>
          <h1 className="text-[30px] font-extrabold leading-tight">{t("reminders.title")}</h1>
          <p className="mt-1 text-muted">{t("reminders.subtitle")}</p>
        </div>
        {!building && (
          <button
            type="button"
            onClick={() => setBuilding(true)}
            className="shrink-0 rounded-full bg-primary px-5 py-2.5 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98]"
          >
            + {t("reminders.new")}
          </button>
        )}
      </header>

      <AnimatePresence initial={false}>
        {building && (
          <motion.div key="builder" initial={{ opacity: 0, y: -8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} className="mt-8">
            <RuleBuilder
              onCancel={() => setBuilding(false)}
              onSave={async (r) => {
                await reminderCreate(r);
                setBuilding(false);
              }}
            />
          </motion.div>
        )}
      </AnimatePresence>

      {reminders.length === 0 && !building ? (
        <p className="mt-16 text-center text-muted">{t("reminders.empty")}</p>
      ) : (
        <ul className="mt-8">
          <AnimatePresence initial={false}>
            {reminders.map((r) => (
              <ReminderItem key={r.id} reminder={r} />
            ))}
          </AnimatePresence>
        </ul>
      )}
    </div>
  );
}
