import { motion } from "motion/react";

export type Mood = "idle" | "wave" | "happy" | "sympathetic" | "sleepy" | "cheer";

const BODY = "M24 70h52a17 17 0 0 0 1.8-33.9A24 24 0 0 0 32.6 33.5 18 18 0 0 0 24 70Z";
const ink = "var(--color-on-primary)";

function Eyes({ mood }: { mood: Mood }) {
  if (mood === "happy" || mood === "cheer") {
    // ^ ^ kapalı mutlu gözler
    return (
      <g stroke={ink} strokeWidth={3} strokeLinecap="round" fill="none">
        <path d="M38 52q4-5 8 0" />
        <path d="M56 52q4-5 8 0" />
      </g>
    );
  }
  if (mood === "sleepy") {
    return (
      <g stroke={ink} strokeWidth={3} strokeLinecap="round">
        <path d="M38 52h8" />
        <path d="M56 52h8" />
      </g>
    );
  }
  return (
    <g fill={ink}>
      {mood === "sympathetic" && (
        <g stroke={ink} strokeWidth={2.4} strokeLinecap="round">
          <path d="M37 44l8 -2.5" />
          <path d="M65 44l-8 -2.5" />
        </g>
      )}
      {/* idle'da 4 sn'de bir göz kırpar */}
      <motion.g
        style={{ transformOrigin: "51px 51px", transformBox: "view-box" }}
        animate={mood === "idle" ? { scaleY: [1, 1, 0.1, 1] } : { scaleY: 1 }}
        transition={mood === "idle" ? { duration: 4, times: [0, 0.92, 0.96, 1], repeat: Infinity } : { duration: 0.2 }}
      >
        <circle cx={42} cy={51} r={3.4} />
        <circle cx={60} cy={51} r={3.4} />
      </motion.g>
    </g>
  );
}

function Mouth({ mood }: { mood: Mood }) {
  const d =
    mood === "happy" || mood === "cheer"
      ? "M44 59q7 7 14 0"
      : mood === "sympathetic"
        ? "M46 61q5 -3 10 0"
        : mood === "sleepy"
          ? "M48 60q3 2 6 0"
          : "M46 59q5 4 10 0";
  return <path d={d} stroke={ink} strokeWidth={2.6} strokeLinecap="round" fill={mood === "happy" || mood === "cheer" ? ink : "none"} />;
}

/** Hadi'nin maskotu: güneşin önünde yumuşak bir bulut. Ruh haline göre canlanır. */
export default function Pofu({ mood = "idle", size = 96, className = "" }: { mood?: Mood; size?: number; className?: string }) {
  const bounce =
    mood === "happy"
      ? { y: [0, -8, 0, -4, 0], transition: { duration: 0.7 } }
      : mood === "cheer"
        ? { y: [0, -10, 0], rotate: [0, -4, 4, 0], transition: { duration: 0.8 } }
        : mood === "sleepy"
          ? { y: [0, 2, 0], transition: { duration: 3, repeat: Infinity } }
          : { y: [0, -2, 0], transition: { duration: 3.2, repeat: Infinity, ease: "easeInOut" as const } };

  return (
    <motion.svg viewBox="0 0 100 80" width={size} height={size * 0.8} className={className} aria-hidden="true" animate={bounce}>
      <motion.circle
        cx={72}
        cy={26}
        r={15}
        fill="var(--color-sun)"
        animate={mood === "cheer" ? { scale: [1, 1.15, 1] } : { scale: 1 }}
        transition={{ duration: 0.8 }}
      />
      {mood === "cheer" && (
        <g fill="var(--color-sun)">
          <motion.path d="M14 22l2 5 5 1-5 2-2 5-2-5-5-2 5-1z" initial={{ scale: 0, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ delay: 0.15 }} />
          <motion.path d="M90 50l1.5 3.5 3.5 1-3.5 1.5-1.5 3.5-1.5-3.5-3.5-1.5 3.5-1z" initial={{ scale: 0, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ delay: 0.3 }} />
        </g>
      )}
      {/* kollar: el sallama ve tezahürat */}
      {(mood === "wave" || mood === "cheer") && (
        <motion.path
          d="M80 56q12 -4 15 -18"
          stroke="var(--color-primary)"
          strokeWidth={6}
          strokeLinecap="round"
          fill="none"
          style={{ transformOrigin: "80px 56px", transformBox: "view-box" }}
          animate={mood === "wave" ? { rotate: [0, -18, 8, -18, 0] } : { rotate: -10 }}
          transition={{ duration: 1.1, repeat: mood === "wave" ? 1 : 0 }}
        />
      )}
      {mood === "cheer" && <path d="M20 56q-12 -4 -15 -18" stroke="var(--color-primary)" strokeWidth={6} strokeLinecap="round" fill="none" />}
      <path d={BODY} fill="var(--color-primary)" />
      <ellipse cx={35} cy={58} rx={4.5} ry={3} fill="#ff8fab" opacity={0.75} />
      <ellipse cx={67} cy={58} rx={4.5} ry={3} fill="#ff8fab" opacity={0.75} />
      <Eyes mood={mood} />
      <Mouth mood={mood} />
      {mood === "sleepy" && (
        <motion.text
          x={78}
          y={40}
          fontSize={12}
          fontWeight={800}
          fill="var(--color-muted)"
          animate={{ opacity: [0, 1, 0], y: [40, 32, 26] }}
          transition={{ duration: 2.4, repeat: Infinity }}
        >
          zZ
        </motion.text>
      )}
    </motion.svg>
  );
}
