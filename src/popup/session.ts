import type { Rating } from "../shared/types";

export interface Session<C extends { id: string }> {
  queue: C[];
  done: string[];
  total: number;
}

export function createSession<C extends { id: string }>(cards: C[]): Session<C> {
  return { queue: [...cards], done: [], total: new Set(cards.map((c) => c.id)).size };
}

export function current<C extends { id: string }>(s: Session<C>): C | undefined {
  return s.queue[0];
}

/**
 * Her cevap kartı oturumda bitirir. "Unuttum" denen kart oturumun sonuna atılmaz: sunucu onu 10 dk sonraya
 * planlar ve sonraki tekrar oturumunda yeniden gelir (hemen tekrar yerine kısa ara daha kalıcı öğretir).
 */
export function answer<C extends { id: string }>(s: Session<C>, _rating: Rating): Session<C> {
  const [head, ...rest] = s.queue;
  if (!head) return s;
  return { ...s, queue: rest, done: s.done.includes(head.id) ? s.done : [...s.done, head.id] };
}

export function progress<C extends { id: string }>(s: Session<C>): { done: number; total: number } {
  return { done: s.done.length, total: s.total };
}
