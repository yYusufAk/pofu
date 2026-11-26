import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

type Win = {
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  close(): Promise<void>;
  isMaximized(): Promise<boolean>;
  onResized(cb: () => void): Promise<() => void>;
};

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function currentWindow(): Promise<Win | null> {
  if (!isTauri) return null;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow() as unknown as Win;
}

function Btn({ label, onClick, danger, children }: { label: string; onClick: () => void; danger?: boolean; children: React.ReactNode }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={`grid h-8 w-10 place-items-center rounded-xl text-muted transition-colors duration-200 focus-visible:outline-2 focus-visible:outline-primary ${
        danger ? "hover:bg-danger hover:text-on-primary" : "hover:bg-soft hover:text-ink"
      }`}
    >
      <svg viewBox="0 0 12 12" width={12} height={12} fill="none" stroke="currentColor" strokeWidth={1.4} strokeLinecap="round" aria-hidden="true">
        {children}
      </svg>
    </button>
  );
}

/**
 * Sistem başlık çubuğunun yerine: uygulamanın arka planıyla aynı renkte, sürüklenebilir ince bir şerit
 * ve temaya uyan yuvarlak pencere düğmeleri. Çift tıklama büyütür/küçültür (Tauri sürükleme bölgesi).
 */
export default function TitleBar() {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);
  const [win, setWin] = useState<Win | null>(null);

  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    void currentWindow().then(async (w) => {
      if (!w || gone) return;
      setWin(w);
      setMaximized(await w.isMaximized());
      const un = await w.onResized(() => void w.isMaximized().then(setMaximized));
      if (gone) un();
      else off = un;
    });
    return () => {
      gone = true;
      off?.();
    };
  }, []);

  return (
    <header data-tauri-drag-region className="flex h-10 shrink-0 select-none items-center justify-end gap-1 px-2">
      <Btn label={t("titlebar.minimize")} onClick={() => void win?.minimize()}>
        <path d="M2.5 6h7" />
      </Btn>
      <Btn label={maximized ? t("titlebar.restore") : t("titlebar.maximize")} onClick={() => void win?.toggleMaximize()}>
        {maximized ? (
          <>
            <rect x="2.5" y="4" width="5.5" height="5.5" rx="1.3" />
            <path d="M4.5 2.5h3.7a1.3 1.3 0 0 1 1.3 1.3v3.7" />
          </>
        ) : (
          <rect x="2.5" y="2.5" width="7" height="7" rx="1.6" />
        )}
      </Btn>
      <Btn label={t("titlebar.close")} onClick={() => void win?.close()} danger>
        <path d="M3 3l6 6M9 3l-6 6" />
      </Btn>
    </header>
  );
}
