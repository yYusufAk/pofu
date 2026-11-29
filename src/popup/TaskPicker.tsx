import { useState } from "react";
import { useTranslation } from "react-i18next";
import { taskCreate } from "../shared/api";
import { formatRemaining } from "../shared/format";
import type { Task } from "../shared/types";

interface Props {
  tasks: Task[];
  /** Seçili kimlikler, sırayla. */
  selected: string[];
  /** 1 → tek seçim (işaret), >1 → sıralı seçim (numara). */
  max: number;
  maxHeight: number;
  label: string;
  onChange: (ids: string[]) => void;
  /** Yeni eklenen görev (listeye ve seçime girer). */
  onAdded: (t: Task) => void;
}

/** Açık işlerden seçme listesi; altında yeni iş ekleme kutusu. */
export default function TaskPicker({ tasks, selected, max, maxHeight, label, onChange, onAdded }: Props) {
  const { t } = useTranslation();
  const [title, setTitle] = useState("");
  const now = Math.floor(Date.now() / 1000);
  const single = max === 1;

  function toggle(id: string) {
    if (selected.includes(id)) onChange(selected.filter((x) => x !== id));
    else if (single) onChange([id]);
    else if (selected.length < max) onChange([...selected, id]);
  }

  async function add() {
    const text = title.trim();
    if (!text) return;
    setTitle("");
    try {
      onAdded(await taskCreate({ title: text, difficulty: "medium", dueAt: null }));
    } catch {
      setTitle(text); // eklenemedi: yazılan kaybolmasın
    }
  }

  return (
    <div>
      <ul className="space-y-1 overflow-y-auto pr-1" style={{ maxHeight }} aria-label={label}>
        {tasks.map((x) => {
          const i = selected.indexOf(x.id);
          const on = i >= 0;
          const full = !on && !single && selected.length >= max;
          const due = x.dueAt ? formatRemaining(x.dueAt, now) : null;
          return (
            <li key={x.id}>
              <button
                type="button"
                role={single ? "radio" : "checkbox"}
                aria-checked={on}
                disabled={full}
                onClick={() => toggle(x.id)}
                className={`flex w-full items-center gap-3 rounded-2xl px-3 py-2 text-left transition-colors focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary ${
                  on ? "bg-soft" : full ? "opacity-45" : "hover:bg-soft/60"
                }`}
              >
                <span
                  className={`grid h-6 w-6 shrink-0 place-items-center rounded-full text-xs font-bold ${on ? "bg-primary text-on-primary" : "border-2 border-muted/40"}`}
                  aria-hidden="true"
                >
                  {on ? (single ? "✓" : i + 1) : ""}
                </span>
                <span className="min-w-0 flex-1 truncate text-[15px]">{x.title}</span>
                {due && <span className={`shrink-0 text-xs tabular-nums ${due.overdue ? "text-danger" : "text-muted"}`}>{due.overdue ? t("today.overdue") : due.text}</span>}
              </button>
            </li>
          );
        })}
      </ul>
      <div className="mt-2 flex gap-2">
        <input
          value={title}
          maxLength={300}
          onChange={(e) => setTitle(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              e.stopPropagation();
              void add();
            }
          }}
          placeholder={t("ritual.addPlaceholder")}
          aria-label={t("ritual.addPlaceholder")}
          className="min-w-0 flex-1 rounded-2xl bg-soft px-4 py-2 text-[15px] outline-none placeholder:text-muted/70 focus-visible:ring-2 focus-visible:ring-primary"
        />
        <button type="button" disabled={!title.trim()} onClick={() => void add()} className="rounded-2xl bg-soft px-4 text-sm font-medium hover:bg-line disabled:opacity-40">
          {t("ritual.add")}
        </button>
      </div>
    </div>
  );
}
