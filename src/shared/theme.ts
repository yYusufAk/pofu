import type { Theme } from "./types";

/** "system" Windows'u izler; "light"/"dark" elle seçilir (<html data-theme>). */
export function applyTheme(theme: Theme | undefined): void {
  const root = document.documentElement;
  if (!theme || theme === "system") delete root.dataset.theme;
  else root.dataset.theme = theme;
}
