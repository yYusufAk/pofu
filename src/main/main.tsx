import React from "react";
import ReactDOM from "react-dom/client";
import "../shared/styles/tokens.css";
import "../shared/i18n";
import App from "./App";

document.body.classList.add("app");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
