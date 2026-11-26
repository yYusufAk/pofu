import { motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import Pofu, { type Mood } from "./Pofu";

const SPEED_PX_PER_S = 42;
const REST_MS: [number, number] = [3500, 9000];
const RESTING_MOODS: Mood[] = ["idle", "idle", "idle", "wave", "sleepy"];

const rand = (a: number, b: number) => a + Math.random() * (b - a);

/** Pofu bulunduğu şeritte ara sıra bir yerlere yürür, durur, etrafına bakınır. Tamamen süs; tıklamaları engellemez. */
export default function PofuWalker({ size = 64, className = "" }: { size?: number; className?: string }) {
  const lane = useRef<HTMLDivElement>(null);
  const [x, setX] = useState(0);
  const [facing, setFacing] = useState<1 | -1>(1);
  const [walking, setWalking] = useState(false);
  const [mood, setMood] = useState<Mood>("idle");
  const [duration, setDuration] = useState(0);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const xRef = useRef(0);

  // Bir süre dinlen, sonra şeritte rastgele bir noktaya yürü.
  const walkSoon = useRef(() => {});
  walkSoon.current = () => {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => {
      const max = Math.max(0, (lane.current?.clientWidth ?? 0) - size);
      if (max < 40) return walkSoon.current();
      const target = rand(0, max);
      setFacing(target >= xRef.current ? 1 : -1);
      setMood("idle");
      setDuration(Math.abs(target - xRef.current) / SPEED_PX_PER_S);
      setWalking(true);
      xRef.current = target;
      setX(target);
    }, rand(...REST_MS));
  };

  useEffect(() => {
    walkSoon.current();
    return () => clearTimeout(timer.current);
  }, []);

  return (
    <div ref={lane} className={`pointer-events-none relative ${className}`} style={{ height: size * 0.8 }} aria-hidden="true">
      <motion.div
        className="absolute bottom-0 left-0"
        animate={{ x }}
        transition={{ duration, ease: "linear" }}
        onAnimationComplete={() => {
          if (!walking) return;
          setWalking(false);
          setMood(RESTING_MOODS[Math.floor(Math.random() * RESTING_MOODS.length)]);
          walkSoon.current();
        }}
      >
        <div style={{ transform: `scaleX(${facing})` }}>
          <Pofu mood={mood} size={size} walking={walking} />
        </div>
      </motion.div>
    </div>
  );
}
