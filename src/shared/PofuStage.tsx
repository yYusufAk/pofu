import { useAnimate } from "motion/react";
import { useEffect, useRef, useState } from "react";
import Pofu, { type Mood } from "./Pofu";

const SIZE = 56;
const SPEED = 46; // px/sn
const rand = (a: number, b: number) => a + Math.random() * (b - a);
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

type Act = "walk" | "umbrella" | "peek" | "climb" | "hop" | "look" | "nap";
/** Yer değiştiren hareketler; yerinde yapılanlardan sonra mutlaka bunlardan biri gelir (hep aynı yerde zıplamasın). */
const MOVES: Act[] = ["walk", "umbrella", "peek", "climb"];
const WEIGHTS: Record<Act, number> = {
  walk: 30,
  umbrella: 16,
  peek: 16,
  climb: 18,
  hop: 8,
  look: 10,
  nap: 8,
};
/** Son bu kadar hareket tekrar seçilmez. */
const NO_REPEAT = 3;

/** Ağırlıklı seçim: son hareketler ve (yerinde bir şey yaptıysa) yine yerinde hareketler hariç. */
export function pickAct(history: Act[], rnd = Math.random): Act {
  const recent = history.slice(-NO_REPEAT);
  const last = history[history.length - 1];
  const mustMove = last !== undefined && !MOVES.includes(last);
  const pool = (Object.keys(WEIGHTS) as Act[]).filter(
    (a) => !recent.includes(a) && (!mustMove || MOVES.includes(a)),
  );
  let r = rnd() * pool.reduce((sum, a) => sum + WEIGHTS[a], 0);
  for (const a of pool) if ((r -= WEIGHTS[a]) < 0) return a;
  return pool[pool.length - 1] ?? "walk";
}

/** Görev bitince Pofu sevinsin: `cheer()` her yerden çağrılabilir. */
export const cheer = () => window.dispatchEvent(new Event("pofu:cheer"));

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
        const { w } = box();
        const span = w - SIZE;
        // Hep aynı köşede dolaşmasın: en az şeridin üçte biri kadar uzağa git.
        let target = rand(0, span);
        for (
          let i = 0;
          i < 4 && Math.abs(target - pos.current.x) < span / 3;
          i++
        )
          target = rand(0, span);
        await walkTo(target);
        setMood(Math.random() < 0.25 ? "wave" : "idle");
        await wait(1400);
        setMood("idle");
      },
      look: async () => {
        setFacing((f) => (f === 1 ? -1 : 1));
        await wait(1100);
        setFacing((f) => (f === 1 ? -1 : 1));
        await wait(900);
      },
      hop: async () => {
        const { x } = pos.current;
        const g = ground();
        setMood("happy");
        await animate(
          scope.current,
          { y: [g, g - 22, g] },
          { duration: 0.55, ease: "easeOut" },
        );
        pos.current = { x, y: g };
        setMood("idle");
      },
      nap: async () => {
        setMood("sleepy");
        await wait(rand(5000, 9000));
        setMood("idle");
      },
      climb: async () => {
        // Yan duvara yürür, döner ve tırmanır; yukarıda bakınır, el sallar, sonra iner.
        const { w, h } = box();
        const el = scope.current as HTMLDivElement;
        const W = el.offsetWidth || SIZE;
        const H = el.offsetHeight || SIZE * 0.8;
        const left =
          pos.current.x < w / 2 ? Math.random() < 0.7 : Math.random() < 0.3;
        const g = ground();
        await walkTo(left ? 0 : w - W);
        // Döndürünce kutu dikleşir: ayaklar duvara değsin.
        const wallX = left ? (H - W) / 2 : w - W / 2 - H / 2;
        const baseY = g - (W - H) / 2;
        setFacing(left ? -1 : 1);
        await animate(
          el,
          { rotate: left ? 90 : -90, x: wallX, y: baseY },
          { duration: 0.35, ease: "easeOut" },
        );
        const top = rand(h * 0.12, h * 0.55);
        setWalking(true);
        await animate(
          el,
          { y: top },
          { duration: (baseY - top) / (SPEED * 0.8), ease: "linear" },
        );
        setWalking(false);
        setMood(Math.random() < 0.5 ? "wave" : "idle");
        await wait(rand(1800, 3200));
        setMood("idle");
        setFacing(left ? 1 : -1);
        setWalking(true);
        await animate(
          el,
          { y: baseY },
          { duration: (baseY - top) / SPEED, ease: "linear" },
        );
        setWalking(false);
        await animate(
          el,
          { rotate: 0, x: left ? 0 : w - W, y: g },
          { duration: 0.3, ease: "easeOut" },
        );
        pos.current = { x: left ? 0 : w - W, y: g };
        await walkTo(
          left ? rand(w * 0.15, w * 0.45) : rand(w * 0.55, w * 0.85 - W),
        );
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
          {
            y: [-SIZE * 2.2, g],
            x: [x, x + 24, x - 18, x + 14, x],
            rotate: [0, 7, -6, 5, 0],
          },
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

    const history: Act[] = [];
    const run = async () => {
      await animate(
        scope.current,
        { x: pos.current.x, y: ground() },
        { duration: 0 },
      );
      pos.current.y = ground();
      while (alive) {
        await wait(rand(4000, 10000));
        if (!alive || busy.current || document.hidden) continue;
        busy.current = true;
        try {
          const act = pickAct(history);
          history.push(act);
          if (history.length > 8) history.shift();
          await acts[act]();
        } catch {
          // ekran değişti, animasyon kesildi: sorun değil
        }
        busy.current = false;
      }
    };
    void run();
    // Geliştirirken hareketleri tek tek denemek için (sadece dev sunucusunda).
    if (import.meta.env.DEV)
      (window as unknown as { __pofu?: (a: Act) => Promise<void> }).__pofu =
        async (a: Act) => {
          busy.current = true;
          await acts[a]().catch((e) => console.error("pofu", e));
          busy.current = false;
        };

    const onCheer = async () => {
      setMood("cheer");
      const g = ground();
      try {
        // Bir hareketin ortasındaysa (duvarda, havada) sadece sevinir, yerinden oynamaz.
        if (!busy.current)
          await animate(
            scope.current,
            { y: [g, g - 30, g] },
            { duration: 0.6, ease: "easeOut" },
          );
      } catch {
        /* yok say */
      }
      await wait(1200);
      setMood("idle");
    };
    const onResize = () =>
      void animate(scope.current, { y: ground() }, { duration: 0.2 });
    window.addEventListener("pofu:cheer", onCheer);
    window.addEventListener("resize", onResize);
    return () => {
      alive = false;
      window.removeEventListener("pofu:cheer", onCheer);
      window.removeEventListener("resize", onResize);
    };
  }, [animate, scope]);

  return (
    <div
      ref={stage}
      className="pointer-events-none fixed bottom-0 left-[72px] right-3 top-10 overflow-hidden"
      aria-hidden="true"
    >
      <div ref={scope} className="absolute left-0 top-0">
        <div style={{ transform: `scaleX(${facing})` }}>
          <Pofu mood={mood} size={SIZE} walking={walking} umbrella={umbrella} />
        </div>
      </div>
    </div>
  );
}
