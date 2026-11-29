import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Task } from "../shared/types";
import TaskPicker from "./TaskPicker";

const MAX = 3;

interface Props {
  tasks: Task[];
  picked: string[];
  celebrating: boolean;
  onSave: (ids: string[]) => void;
  onLater: () => void;
  onSkip: () => void;
}

/** Sabah planı: bugünün en önemli (en fazla 3) işi. */
export default function MorningPopup({ tasks, picked, celebrating, onSave, onLater, onSkip }: Props) {
  const { t } = useTranslation();
  const [list, setList] = useState(tasks);
  const [ids, setIds] = useState(() => picked.filter((id) => tasks.some((x) => x.id === id)).slice(0, MAX));

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onLater();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onLater]);

  return (
    <div>
      <p className="font-display text-[15px] font-bold text-primary-strong">{celebrating ? t("popup.great") : t("ritual.morning.kicker")}</p>
      <h1 className="mt-1 text-[24px] font-extrabold leading-tight">{t("ritual.morning.title")}</h1>
      <p className="mb-3 mt-1 text-[15px] text-muted">{t(list.length > 0 ? "ritual.morning.sub" : "ritual.morning.subEmpty")}</p>
      <TaskPicker
        tasks={list}
        selected={ids}
        max={MAX}
        maxHeight={216}
        label={t("ritual.morning.title")}
        onChange={setIds}
        onAdded={(x) => {
          setList((l) => [x, ...l]);
          setIds((cur) => (cur.length < MAX ? [...cur, x.id] : cur));
        }}
      />
      <button
        type="button"
        disabled={ids.length === 0 || celebrating}
        onClick={() => onSave(ids)}
        className="mt-4 w-full rounded-full bg-primary py-3 font-semibold text-on-primary transition-transform hover:scale-[1.02] active:scale-[0.98] disabled:opacity-40"
      >
        {t("ritual.morning.save")}
      </button>
      <div className="mt-2 flex justify-center gap-2">
        <button type="button" onClick={onLater} className="rounded-full px-4 py-1.5 text-sm text-muted hover:text-ink">
          {t("ritual.later")}
        </button>
        <button type="button" onClick={onSkip} className="rounded-full px-4 py-1.5 text-sm text-muted hover:text-ink">
          {t("ritual.skip")}
        </button>
      </div>
    </div>
  );
}
