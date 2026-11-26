import { useTranslation } from "react-i18next";

/** Task 7'de CSV / Anki içe-dışa aktarma ile doldurulur. */
export default function ImportPanel() {
  const { t } = useTranslation();
  return <p className="text-sm text-muted">{t("memory.importSoon")}</p>;
}
