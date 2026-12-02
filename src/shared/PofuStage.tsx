import { useAnimate } from "motion/react";
import { useEffect, useRef, useState } from "react";
import Pofu, { type Mood } from "./Pofu";

const SIZE = 56;
const SPEED = 46; // px/sn
const rand = (a: number, b: number) => a + Math.random() * (b - a);
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

type Act = "walk" | "umbrella" | "peek" | "hop" | "nap" | "look";
const WEIGHTS: [Act, number][] = [
  ["walk", 34],
  ["umbrella", 14],
  ["peek", 14],
  ["hop", 12],
  ["look", 16],
  ["nap", 10],
];

function pick(): Act {
  let r = Math.random() * WEIGHTS.reduce((s, [, w]) => s + w, 0);
  for (const [a, w] of WEIGHTS) if ((r -= w) < 0) return a;
  return "walk";
}

/** Görev bitince Pofu sevinsin: `cheer()` her yerden çağrılabilir. */
export const cheer = () => window.dispatchEvent(new Event("hadi:cheer"));

/**
 * Pofu ekranda kendi hâlinde yaşar: altta yürür, şemsiyeyle yukarıdan süzülür, kenardan bakar, zıplar, uyuklar.
 * Tamamen süs: tıklamaları engellemez, içeriğin önüne geçmez.
 */
export default function PofuStage() {
  const [scope, animate] = useAnimate<HTMLDivElement>();
  const stage = useRef<HTMLDivElement>(null);
  const [mood, setMood] = useState<Mood>("idle");
  const [walking, setWalking] = useState(false);
  const [umbrella, setUmbrella] = useState(false);
  const [facing, setFacing] = useState<1 | -1>(1);
  const pos = useRef({ x: 40, y: 0 });
  const busy = useRef(false);

  useEffect(() => {
    let alive = true;
    const box = () => {
      const s = stage.current;
      return { w: s?.clientWidth ?? 600, h: s?.clientHeight ?? 400 };
    };
    const ground = () => box().h - SIZE * 0.8 - 6;
    const move = async (x: number, y: number, duration: number) => {
      pos.current = { x, y };
      await animate(scope.current, { x, y }, { duration, ease: "linear" });
    };
    const walkTo = async (x: number) => {
      const d = Math.abs(x - pos.current.x);
      if (d < 4) return;
      setFacing(x >= pos.current.x ? 1 : -1);
      setWalking(true);
      await move(x, ground(), d / SPEED);
      setWalking(false);
    };

    const acts: Record<Act, () => Promise<void>> = {
      walk: async () => {
        setMood("idle");
        await walkTo(rand(0, box().w - SIZE));
        setMood(Math.random() < 0.3 ? "wave" : "idle");
        await wait(1600);
      },
      look: async () => {
        setFacing((f) => (f === 1 ? -1 : 1));
        await wait(900);
        setFacing((f) => (f === 1 ? -1 : 1));
        setMood("happy");
        await wait(1200);
        setMood("idle");
      },
      hop: async () => {
        const { x } = pos.current;
        const g = ground();
        setMood("happy");
        await animate(scope.current, { y: [g, g - 26, g, g - 12, g] }, { duration: 0.9, ease: "easeOut" });
        pos.current = { x, y: g };
        setMood("idle");
      },
      nap: async () => {
        setMood("sleepy");
        await wait(rand(5000, 9000));
        setMood("idle");
      },
      peek: async () => {
        // Kenara yürüyüp ekrandan çıkar, sonra kafasını uzatır, el sallar, geri çekilir ve döner.
        const { w } = box();
        const left = Math.random() < 0.5;
        await walkTo(left ? -SIZE * 1.1 : w + SIZE * 0.1);
        await wait(rand(1500, 3000));
        setFacing(left ? 1 : -1);
        const g = ground();
        await move(left ? -SIZE * 0.45 : w - SIZE * 0.55, g, 0.6);
        setMood("wave");
        await wait(2200);
        setMood("idle");
        await move(left ? -SIZE * 1.1 : w + SIZE * 0.1, g, 0.5);
        await wait(rand(800, 1600));
        await walkTo(left ? rand(20, w / 3) : rand((2 * w) / 3, w - SIZE - 20));
      },
      umbrella: async () => {
        // Ekranın dışına çıkar, yukarıdan şemsiyeyle sallanarak süzülür, iner ve şemsiyeyi kapatır.
        const { w } = box();
        const x = rand(30, Math.max(40, w - SIZE - 60));
        await walkTo(pos.current.x < w / 2 ? -SIZE * 1.2 : w + SIZE * 0.2);
        setUmbrella(true);
        setMood("happy");
        await animate(scope.current, { x, y: -SIZE * 2.2 }, { duration: 0 });
        const g = ground();
        await animate(
          scope.current,
          { y: [-SIZE * 2.2, g], x: [x, x + 24, x - 18, x + 14, x], rotate: [0, 7, -6, 5, 0] },
          { duration: Math.max(5, g / 55), ease: "easeInOut" },
        );
        pos.current = { x, y: g };
        await wait(500);
        setUmbrella(false);
        setMood("cheer");
        await wait(1400);
        setMood("idle");
      },
    };

    const run = async () => {
      await animate(scope.current, { x: pos.current.x, y: ground() }, { duration: 0 });
      pos.current.y = ground();
      while (alive) {
        await wait(rand(3500, 9000));
        if (!alive || busy.current || document.hidden) continue;
        busy.current = true;
        try {
          await acts[pick()]();
        } catch {
          // ekran değişti, animasyon kesildi: sorun değil
        }
        busy.current = false;
      }
    };
    void run();
    // Geliştirirken hareketleri tek tek denemek için (sadece dev sunucusunda).
    if (import.meta.env.DEV) (window as unknown as { __pofu?: (a: Act) => Promise<void> }).__pofu = (a: Act) => acts[a]();

    const onCheer = async () => {
      setMood("cheer");
      const g = ground();
      try {
        await animate(scope.current, { y: [g, g - 30, g] }, { duration: 0.6, ease: "easeOut" });
      } catch {
        /* yok say */
      }
      await wait(1200);
      setMood("idle");
    };
    const onResize = () => void animate(scope.current, { y: ground() }, { duration: 0.2 });
    window.addEventListener("hadi:cheer", onCheer);
    window.addEventListener("resize", onResize);
    return () => {
      alive = false;
      window.removeEventListener("hadi:cheer", onCheer);
      window.removeEventListener("resize", onResize);
    };
  }, [animate, scope]);

  return (
    <div ref={stage} className="pointer-events-none fixed bottom-0 left-[72px] right-3 top-10 overflow-hidden" aria-hidden="true">
      <div ref={scope} className="absolute left-0 top-0">
        <div style={{ transform: `scaleX(${facing})` }}>
          <Pofu mood={mood} size={SIZE} walking={walking} umbrella={umbrella} />
        </div>
      </div>
    </div>
  );
}
