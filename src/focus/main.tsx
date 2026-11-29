import React from "react";
import { MotionConfig } from "motion/react";
import ReactDOM from "react-dom/client";
import "../shared/styles/tokens.css";
import "../shared/i18n";
import FocusPill from "./FocusPill";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <MotionConfig reducedMotion="never">
      <FocusPill />
    </MotionConfig>
  </React.StrictMode>,
);
