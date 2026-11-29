import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { backupJson, backupNow, backupOpenFolder, backupRestore, backupRestoreJson, backupsList, onBackupsChanged } from "../../shared/api";
import { downloadText, stamp } from "../../shared/download";
import { formatPast, formatSize } from "../../shared/format";
import { soft } from "../../shared/motion";
import type { BackupInfo } from "../../shared/types";

const btn = "rounded-full bg-soft px-4 py-2 text-sm font-medium transition-colors hover:bg-line disabled:opacity-50 focus-visible:outline-2 focus-visible:outline-primary";

type Pending = { kind: "file"; backup: BackupInfo } | { kind: "json"; name: string; text: string };

/** Ayarlar › Yedekler: otomatik yedekler, elle yedek, geri yükleme. */
export default function BackupSection() {
  const { t } = useTranslation();
  const [list, setList] = useState<BackupInfo[]>([]);
  const [open, setOpen] = useState(false);
  const [pending, setPending] = useState<Pending | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<{ ok: boolean; text: string } | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const now = new Date();

  const refresh = useCallback(() => void backupsList().then(setList).catch(() => setList([])), []);
  useEffect(() => {
    refresh();
    const un = onBackupsChanged(refresh);
    return () => void un.then((f) => f());
  }, [refresh]);

  const last = list[0];
  const label = (b: BackupInfo) => `${formatPast(b.createdAt, now)} · ${t(`settings.backup.kinds.${b.kind}`)} · ${formatSize(b.size)}`;

  async function run(job: () => Promise<unknown>, okText: string) {
    setBusy(true);
    setStatus(null);
    try {
      await job();
      setStatus({ ok: true, text: okText });
    } catch (e) {
      const msg = String(e);
      const key = msg.includes("newer version") ? "newer" : msg.includes("not a Hadi backup") ? "notOurs" : msg.includes("damaged") ? "damaged" : "failed";
      setStatus({ ok: false, text: t(`settings.backup.errors.${key}`) });
    } finally {
      setBusy(false);
      setPending(null);
    }
  }

  async function chooseJson(f: File) {
    setStatus(null);
    setPending({ kind: "json", name: f.name, text: await f.text() });
    if (file.current) file.current.value = "";
  }

  const confirmBox = (p: Pending) => (
    <motion.div
      initial={{ opacity: 0, height: 0 }}
      animate={{ opacity: 1, height: "auto" }}
      exit={{ opacity: 0, height: 0 }}
      transition={soft(0.2)}
      className="overflow-hidden"
    >
      <div role="alertdialog" aria-label={t("settings.backup.restore")} className="mt-1 rounded-2xl border border-line px-4 py-3 text-sm">
        <p>{t("settings.backup.confirm", { name: p.kind === "file" ? formatPast(p.backup.createdAt, now) : p.name })}</p>
        <div className="mt-3 flex gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => void run(() => (p.kind === "file" ? backupRestore(p.backup.name) : backupRestoreJson(p.text)), t("settings.backup.restored"))}
            className="rounded-full bg-primary px-4 py-2 font-semibold text-on-primary disabled:opacity-50"
          >
            {t("settings.backup.confirmYes")}
          </button>
          <button type="button" disabled={busy} onClick={() => setPending(null)} className="rounded-full px-4 py-2 text-muted hover:text-ink">
            {t("settings.backup.cancel")}
          </button>
        </div>
      </div>
    </motion.div>
  );

  return (
    <>
      <div className="flex items-center justify-between gap-6">
        <div className="min-w-0">
          <p className="text-[15px]">{t("settings.backup.last")}</p>
          <p className="text-sm text-muted">{last ? label(last) : t("settings.backup.none")}</p>
        </div>
        <button type="button" disabled={busy} onClick={() => void run(() => backupNow().then(setList), t("settings.backup.made"))} className={btn}>
          {t("settings.backup.now")}
        </button>
      </div>

      <div>
        <div className="flex items-center justify-between gap-6">
          <div className="min-w-0">
            <p className="text-[15px]">{t("settings.backup.restore")}</p>
            <p className="text-sm text-muted">{t("settings.backup.restoreHint")}</p>
          </div>
          <button type="button" aria-expanded={open} disabled={list.length === 0} onClick={() => setOpen(!open)} className={btn}>
            {open ? t("settings.backup.hide") : t("settings.backup.show", { count: list.length })}
          </button>
        </div>
        <AnimatePresence initial={false}>
          {open && list.length > 0 && (
            <motion.ul
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              transition={soft(0.24)}
              className="mt-3 max-h-72 overflow-y-auto"
            >
              {list.map((b) => (
                <li key={b.name} className="border-t border-line py-2 first:border-t-0">
                  <div className="flex items-center justify-between gap-4 text-sm">
                    <span className="min-w-0 truncate tabular-nums">{label(b)}</span>
                    <button type="button" disabled={busy} onClick={() => setPending({ kind: "file", backup: b })} className="shrink-0 rounded-full px-3 py-1 text-primary hover:bg-soft">
                      {t("settings.backup.restoreOne")}
                    </button>
                  </div>
                  <AnimatePresence initial={false}>{pending?.kind === "file" && pending.backup.name === b.name && confirmBox(pending)}</AnimatePresence>
                </li>
              ))}
            </motion.ul>
          )}
        </AnimatePresence>
      </div>

      <div>
        <div className="flex items-center justify-between gap-6">
          <div className="min-w-0">
            <p className="text-[15px]">{t("settings.backup.json")}</p>
            <p className="text-sm text-muted">{t("settings.backup.jsonHint")}</p>
          </div>
          <div className="flex shrink-0 gap-2">
            <button type="button" onClick={() => void backupJson().then((j) => downloadText(`hadi-yedek-${stamp()}.json`, j, "application/json"))} className={btn}>
              {t("settings.backup.download")}
            </button>
            <input
              ref={file}
              type="file"
              accept=".json,application/json"
              className="sr-only"
              id="backup-json"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void chooseJson(f);
              }}
            />
            <label htmlFor="backup-json" className={`${btn} cursor-pointer`}>
              {t("settings.backup.upload")}
            </label>
          </div>
        </div>
        <AnimatePresence initial={false}>{pending?.kind === "json" && confirmBox(pending)}</AnimatePresence>
      </div>

      <div className="flex items-center justify-between gap-6">
        <p className="text-[15px]">{t("settings.backup.folder")}</p>
        <button type="button" onClick={() => void backupOpenFolder().catch(() => undefined)} className={btn}>
          {t("settings.backup.openFolder")}
        </button>
      </div>

      {status && (
        <p role="status" className={`text-sm font-medium ${status.ok ? "text-success" : "text-danger"}`}>
          {status.text}
        </p>
      )}
    </>
  );
}
