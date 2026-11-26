import React from "react";
import ReactDOM from "react-dom/client";
import "../shared/styles/tokens.css";
import "../shared/i18n";
import PopupApp from "./PopupApp";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <PopupApp />
  </React.StrictMode>,
);
