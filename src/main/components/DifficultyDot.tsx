import type { Difficulty } from "../../shared/types";

const size: Record<Difficulty, number> = { easy: 8, medium: 10, hard: 12 };

export default function DifficultyDot({ value, muted = false }: { value: Difficulty; muted?: boolean }) {
  const s = size[value];
  return (
    <span
      aria-hidden="true"
      className="inline-block shrink-0 rounded-full"
      style={{ width: s, height: s, background: muted ? "var(--color-muted)" : `var(--color-${value})` }}
    />
  );
}
