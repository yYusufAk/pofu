import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { backupJson, cardsExportCsv, cardsImport } from "../../shared/api";
import { decodeText } from "../../shared/decode";

function download(name: string, text: string, type: string) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

const stamp = () => new Date().toISOString().slice(0, 10);

/** `deck`: içe aktarılan kartların gideceği kategori. */
export default function ImportPanel({ deck }: { deck: string }) {
  const { t } = useTranslation();
  const file = useRef<HTMLInputElement>(null);
  const [status, setStatus] = useState<{ ok: boolean; text: string } | null>(null);

  async function onFile(f: File) {
    setStatus(null);
    try {
      const text = decodeText(new Uint8Array(await f.arrayBuffer()));
      const format = f.name.toLowerCase().endsWith(".txt") ? "ankiTxt" : "csv";
      const n = await cardsImport(text, format, deck);
      setStatus({ ok: true, text: t("memory.io.imported", { count: n }) });
    } catch {
      setStatus({ ok: false, text: t("memory.io.failed") });
    } finally {
      if (file.current) file.current.value = "";
    }
  }

  const btn = "rounded-full bg-soft px-4 py-2.5 text-sm font-medium transition-colors hover:bg-line focus-visible:outline-2 focus-visible:outline-primary";

  return (
    <div className="grid gap-5 sm:grid-cols-2">
      <div>
        <p className="font-semibold">{t("memory.io.importTitle")}</p>
        <p className="mt-1 text-sm text-muted">{t("memory.io.importHint")}</p>
        <input
          ref={file}
          type="file"
          accept=".csv,.txt,text/csv,text/plain"
          className="sr-only"
          id="card-import"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) void onFile(f);
          }}
        />
        <label htmlFor="card-import" className={`${btn} mt-3 inline-block cursor-pointer bg-primary text-on-primary hover:bg-primary-strong`}>
          {t("memory.io.choose")}
        </label>
        {status && (
          <p role="status" className={`mt-2 text-sm ${status.ok ? "text-success" : "text-danger"}`}>
            {status.text}
          </p>
        )}
      </div>
      <div>
        <p className="font-semibold">{t("memory.io.exportTitle")}</p>
        <div className="mt-3 flex flex-col items-start gap-2">
          <button type="button" className={btn} onClick={() => void cardsExportCsv().then((csv) => download(`hadi-kartlar-${stamp()}.csv`, csv, "text/csv"))}>
            {t("memory.io.exportCsv")}
          </button>
          <button type="button" className={btn} onClick={() => void backupJson().then((j) => download(`hadi-yedek-${stamp()}.json`, j, "application/json"))}>
            {t("memory.io.backup")}
          </button>
        </div>
      </div>
    </div>
  );
}
