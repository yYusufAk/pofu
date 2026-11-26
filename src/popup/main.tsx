import React from "react";
import { MotionConfig } from "motion/react";
import ReactDOM from "react-dom/client";
import "../shared/styles/tokens.css";
import "../shared/i18n";
import PopupApp from "./PopupApp";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {/* Kullanıcı kararı: Windows "animasyon efektleri" kapalı olsa da animasyonlar gösterilir. */}
    <MotionConfig reducedMotion="never">
      <PopupApp />
    </MotionConfig>
  </React.StrictMode>,
);
