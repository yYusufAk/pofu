import { motion } from "motion/react";

export type Mood = "idle" | "wave" | "happy" | "sympathetic" | "sleepy" | "cheer";

const BODY = "M24 66h52a17 17 0 0 0 1.8-33.9A24 24 0 0 0 32.6 29.5 18 18 0 0 0 24 66Z";
const SKIN = "var(--color-pofu)";
const FACE = "#28305e";
const LIMB = { stroke: SKIN, strokeWidth: 7, strokeLinecap: "round" as const, fill: "none" };

function Eyes({ mood }: { mood: Mood }) {
  if (mood === "happy" || mood === "cheer") {
    return (
      <g stroke={FACE} strokeWidth={3} strokeLinecap="round" fill="none">
        <path d="M38 48q4-5 8 0" />
        <path d="M56 48q4-5 8 0" />
      </g>
    );
  }
  if (mood === "sleepy") {
    return (
      <g stroke={FACE} strokeWidth={3} strokeLinecap="round">
        <path d="M38 48h8" />
        <path d="M56 48h8" />
      </g>
    );
  }
  return (
    <g fill={FACE}>
      {mood === "sympathetic" && (
        <g stroke={FACE} strokeWidth={2.4} strokeLinecap="round">
          <path d="M37 40l8 -2.5" />
          <path d="M65 40l-8 -2.5" />
        </g>
      )}
      <motion.g
        style={{ transformOrigin: "51px 47px", transformBox: "view-box" }}
        animate={mood === "idle" ? { scaleY: [1, 1, 0.1, 1] } : { scaleY: 1 }}
        transition={mood === "idle" ? { duration: 4, times: [0, 0.92, 0.96, 1], repeat: Infinity } : { duration: 0.2 }}
      >
        <circle cx={42} cy={47} r={3.6} />
        <circle cx={60} cy={47} r={3.6} />
        <circle cx={43.2} cy={45.8} r={1.1} fill="#fff" />
        <circle cx={61.2} cy={45.8} r={1.1} fill="#fff" />
      </motion.g>
    </g>
  );
}

function Mouth({ mood }: { mood: Mood }) {
  const open = mood === "happy" || mood === "cheer";
  const d = open ? "M44 55q7 7 14 0" : mood === "sympathetic" ? "M46 57q5 -3 10 0" : mood === "sleepy" ? "M48 56q3 2 6 0" : "M46 55q5 4 10 0";
  return <path d={d} stroke={FACE} strokeWidth={2.6} strokeLinecap="round" fill={open ? FACE : "none"} />;
}

/** Sağ kolun pozları (omuz gövdenin içinde, sadece uç kısmı görünür). Sol kol bunun aynası. */
const ARM = {
  down: [86, 58, 8, 2, 10, 9],
  droop: [86, 60, 6, 4, 7, 10],
  back: [86, 58, 6, 5, 4, 11],
  up: [84, 50, 8, -4, 11, -14],
  upWide: [84, 50, 10, -1, 14, -10],
} as const;
type Pose = keyof typeof ARM;
const armPath = (pose: Pose, left: boolean) => {
  const [x, y, cx, cy, ex, ey] = ARM[pose];
  return left ? `M${100 - x} ${y}q${-cx} ${cy} ${-ex} ${ey}` : `M${x} ${y}q${cx} ${cy} ${ex} ${ey}`;
};

/** Kollar ruh haline göre: sarkık, el sallayan, iki kol havada; yürürken sallanır. */
function Arms({ mood, walking, umbrella }: { mood: Mood; walking: boolean; umbrella: boolean }) {
  const rest: Pose = mood === "cheer" ? "up" : mood === "sympathetic" || mood === "sleepy" ? "droop" : "down";
  const arm = (left: boolean) => {
    if (umbrella && !left) return { d: armPath("up", false) };
    if (walking) return { d: [armPath(left ? "down" : "back", left), armPath(left ? "back" : "down", left), armPath(left ? "down" : "back", left)] };
    if (mood === "wave" && !left) return { d: ["up", "upWide", "up", "upWide", "up"].map((p) => armPath(p as Pose, false)) };
    return { d: armPath(rest, left) };
  };
  const t = walking ? { duration: 0.6, repeat: Infinity } : mood === "wave" ? { duration: 1.2, repeat: 1 } : { duration: 0.35 };
  return (
    <g {...LIMB}>
      <motion.path initial={false} animate={arm(true)} transition={t} />
      <motion.path initial={false} animate={arm(false)} transition={t} />
    </g>
  );
}

/** Sağ elde tutulan pastel şemsiye (kubbe bulutun üstünde). */
function Umbrella() {
  return (
    <motion.g initial={{ scale: 0.3, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} style={{ transformOrigin: "95px 36px", transformBox: "view-box" }}>
      <path d="M95 36V-6" stroke="#8a6d5a" strokeWidth={2.4} strokeLinecap="round" />
      <path d="M60 -4Q95 -46 130 -4Q121 -10 112.5 -4Q104 -10 95 -4Q86 -10 77.5 -4Q69 -10 60 -4Z" fill="var(--color-hard)" opacity={0.92} />
      <path d="M95 -36Q84 -20 77.5 -4M95 -36Q106 -20 112.5 -4" stroke="#fff" strokeOpacity={0.45} strokeWidth={1.4} fill="none" />
      <circle cx={95} cy={-37} r={2} fill="#8a6d5a" />
    </motion.g>
  );
}

function Feet({ walking }: { walking: boolean }) {
  // Ayaklar sırayla kalkar: sol, sonra sağ.
  const step = (left: boolean) => (walking ? { y: left ? [0, -4, 0, 0, 0] : [0, 0, 0, -4, 0] } : { y: 0 });
  const t = walking ? { duration: 0.6, repeat: Infinity, ease: "easeInOut" as const } : { duration: 0.2 };
  return (
    <g fill={SKIN}>
      <motion.ellipse cx={40} cy={70} rx={7} ry={4.5} animate={step(true)} transition={t} />
      <motion.ellipse cx={60} cy={70} rx={7} ry={4.5} animate={step(false)} transition={t} />
    </g>
  );
}

/**
 * Hadi'nin maskotu Pofu: kolları ve ayakları olan yumuşak, açık mavi bir bulut.
 * `walking` iken ayakları sırayla adım atar, kolları sallanır, gövdesi hafifçe zıplar.
 */
export default function Pofu({
  mood = "idle",
  size = 96,
  walking = false,
  umbrella = false,
  className = "",
}: {
  mood?: Mood;
  size?: number;
  walking?: boolean;
  /** Yukarıdan süzülürken şemsiye tutar. */
  umbrella?: boolean;
  className?: string;
}) {
  const bounce = walking
    ? { y: [0, -2.5, 0], rotate: [-2, 2, -2], transition: { duration: 0.6, repeat: Infinity } }
    : mood === "happy"
      ? { y: [0, -8, 0, -4, 0], rotate: 0, transition: { duration: 0.7 } }
      : mood === "cheer"
        ? { y: [0, -10, 0], rotate: [0, -4, 4, 0], transition: { duration: 0.8 } }
        : mood === "sleepy"
          ? { y: [0, 1.5, 0], rotate: 0, transition: { duration: 3, repeat: Infinity } }
          : { y: [0, -1.5, 0], rotate: 0, transition: { duration: 3.2, repeat: Infinity, ease: "easeInOut" as const } };

  return (
    <motion.svg viewBox="0 0 100 80" width={size} height={size * 0.8} className={className} aria-hidden="true" animate={bounce} overflow="visible">
      {mood === "cheer" && (
        <g fill="var(--color-sun)">
          <motion.path d="M10 16l2 5 5 1-5 2-2 5-2-5-5-2 5-1z" initial={{ scale: 0, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ delay: 0.15 }} />
          <motion.path d="M90 14l1.5 3.5 3.5 1-3.5 1.5-1.5 3.5-1.5-3.5-3.5-1.5 3.5-1z" initial={{ scale: 0, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ delay: 0.3 }} />
        </g>
      )}
      <Feet walking={walking} />
      <Arms mood={mood} walking={walking} umbrella={umbrella} />
      {umbrella && <Umbrella />}
      <path d={BODY} fill={SKIN} />
      <ellipse cx={35} cy={54} rx={4.5} ry={3} fill="#ff8fab" opacity={0.8} />
      <ellipse cx={67} cy={54} rx={4.5} ry={3} fill="#ff8fab" opacity={0.8} />
      <Eyes mood={mood} />
      <Mouth mood={mood} />
      {mood === "sleepy" && (
        <motion.text x={78} y={30} fontSize={12} fontWeight={800} fill="var(--color-muted)" animate={{ opacity: [0, 1, 0], y: [30, 22, 16] }} transition={{ duration: 2.4, repeat: Infinity }}>
          zZ
        </motion.text>
      )}
    </motion.svg>
  );
}
