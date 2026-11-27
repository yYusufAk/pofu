import type { Rating } from "../shared/types";

/** Bir kart oturumda en fazla bu kadar kez yeniden kuyruğa girer ("Tekrar" sonsuz döngü olmasın). */
const MAX_REQUEUE = 2;

export interface Session<C extends { id: string }> {
  queue: C[];
  requeued: Record<string, number>;
  done: string[];
  total: number;
}

export function createSession<C extends { id: string }>(cards: C[]): Session<C> {
  return { queue: [...cards], requeued: {}, done: [], total: new Set(cards.map((c) => c.id)).size };
}

export function current<C extends { id: string }>(s: Session<C>): C | undefined {
  return s.queue[0];
}

/** "Tekrar" kartı sona atar (en fazla 2 kez); diğer puanlar kartı bitirir. */
/** "Tekrar" soru-cevap kartını oturumun sonuna atar; hatırlatma kartı ise sunucuda sonraya planlanır, oturumda tekrar gelmez. */
export function answer<C extends { id: string; kind?: string }>(s: Session<C>, rating: Rating): Session<C> {
  const [head, ...rest] = s.queue;
  if (!head) return s;
  const times = s.requeued[head.id] ?? 0;
  if (rating === "again" && head.kind !== "exposure" && times < MAX_REQUEUE) {
    return { ...s, queue: [...rest, head], requeued: { ...s.requeued, [head.id]: times + 1 } };
  }
  return { ...s, queue: rest, done: s.done.includes(head.id) ? s.done : [...s.done, head.id] };
}

export function progress<C extends { id: string }>(s: Session<C>): { done: number; total: number } {
  return { done: s.done.length, total: s.total };
}
