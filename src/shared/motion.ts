import type { Transition } from "motion/react";

/**
 * Pofu'nun hareket dili: yumuşak, kısa, abartısız.
 * - Her şey aynı yavaşlama eğrisiyle oturur (hızlı başlar, nazikçe durur).
 * - Kaymalar küçük (6–16 px); büyümeler 0.95'ten başlar.
 * - Yaylar neredeyse hiç zıplamaz (yüksek sönüm).
 */
export const EASE_SOFT = [0.22, 1, 0.36, 1] as const;

export const soft = (duration = 0.24): Transition => ({ duration, ease: EASE_SOFT });

/** Liste satırları (görev, hatırlatıcı, kart): belirip yerine oturur. */
export const listItem = {
  initial: { opacity: 0, y: -8 },
  animate: { opacity: 1, y: 0, transition: { type: "spring", stiffness: 260, damping: 30 } as Transition },
  exit: { opacity: 0, height: 0, marginTop: 0, transition: soft(0.22) },
};

/** Pop-up kartı girişi: hafifçe büyüyüp yükselir, zıplamadan oturur. */
export const popupCard = {
  initial: { opacity: 0, scale: 0.95, y: 14 },
  animate: { opacity: 1, scale: 1, y: 0 },
  transition: { type: "spring", stiffness: 220, damping: 26 } as Transition,
};

/** Adım adım akan içerik (onboarding, tekrar kartları, kural seçici). */
export const step = (dx = 16) => ({
  initial: { opacity: 0, x: dx },
  animate: { opacity: 1, x: 0 },
  exit: { opacity: 0, x: -dx },
  transition: soft(0.24),
});
