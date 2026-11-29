import type { Card } from "./types";

const FACTOR = 19 / 81;
const DAY = 86_400;

/** FSRS unutma eğrisi: kartın şu an hatırlanma olasılığı (0–1). Hiç çalışılmamış kartta null. */
export function recall(c: Pick<Card, "state" | "stability" | "lastReviewAt">, nowSec: number): number | null {
  if (c.state === "new" || !c.stability || c.lastReviewAt === null) return null;
  const days = Math.max(0, nowSec - c.lastReviewAt) / DAY;
  return (1 + (FACTOR * days) / c.stability) ** -0.5;
}

export type CardSort = "recall" | "newest";

/** "recall": unutulma riski en yüksek kart önce, yeniler sonda. "newest": son eklenen önce. */
export function sortCards<C extends Pick<Card, "state" | "stability" | "lastReviewAt" | "createdAt">>(cards: C[], by: CardSort, nowSec: number): C[] {
  if (by === "newest") return [...cards].sort((a, b) => b.createdAt - a.createdAt);
  return [...cards].sort((a, b) => (recall(a, nowSec) ?? 2) - (recall(b, nowSec) ?? 2) || b.createdAt - a.createdAt);
}
