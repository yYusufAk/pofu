// Ses dosyası yok: yumuşak tonlar Web Audio ile anında sentezlenir (çevrimdışı, telifsiz, uygulamaya bayt eklemez).

export type ChimeKind = "task" | "reminder" | "review" | "done";

type Note = { hz: number; at: number; dur: number; wave?: OscillatorType };

const E5 = 659.25;
const A5 = 880;
const C5 = 523.25;
const G5 = 783.99;
const C6 = 1046.5;
const E6 = 1318.51;
const G6 = 1567.98;

const MELODIES: Record<ChimeKind, Note[]> = {
  task: [
    { hz: E5, at: 0, dur: 0.22 },
    { hz: A5, at: 0.12, dur: 0.32 },
  ],
  reminder: [
    { hz: C5, at: 0, dur: 0.2 },
    { hz: E5, at: 0.1, dur: 0.2 },
    { hz: G5, at: 0.2, dur: 0.34 },
  ],
  review: [
    { hz: G5, at: 0, dur: 0.4, wave: "triangle" },
    { hz: G5 * 2, at: 0.02, dur: 0.32 },
  ],
  done: [
    { hz: C6, at: 0, dur: 0.14 },
    { hz: E6, at: 0.07, dur: 0.14 },
    { hz: G6, at: 0.14, dur: 0.3 },
  ],
};

const PEAK_GAIN = 0.08;
const RESUME_GRACE_MS = 400;

let shared: AudioContext | null | undefined;

function defaultContext(): AudioContext | null {
  if (shared !== undefined) return shared;
  const Ctor = typeof window !== "undefined" ? (window.AudioContext ?? null) : null;
  shared = Ctor ? new Ctor() : null;
  return shared;
}

/** Türe göre kısa (< 0,6 sn), alçak sesli bir ton çalar. Ses yoksa ya da hata olursa sessizce geçer. */
export function chime(kind: ChimeKind, ctx: AudioContext | null = defaultContext()): void {
  if (!ctx) return;
  if (ctx.state === "suspended") {
    // Odaksız pop-up'ta bağlam askıda başlayabilir. Hemen açılırsa çal; geç açılırsa o sesi atla
    // (yoksa notalar birikip sonradan "Yaptım" sesiyle üst üste çalar).
    const asked = Date.now();
    ctx
      .resume()
      .then(() => {
        if (Date.now() - asked < RESUME_GRACE_MS) play(kind, ctx);
      })
      .catch(() => undefined);
    return;
  }
  play(kind, ctx);
}

function play(kind: ChimeKind, ctx: AudioContext): void {
  try {
    const t0 = ctx.currentTime + 0.01;
    for (const n of MELODIES[kind]) {
      const gain = ctx.createGain();
      gain.gain.setValueAtTime(0, t0 + n.at);
      gain.gain.linearRampToValueAtTime(PEAK_GAIN, t0 + n.at + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, t0 + n.at + n.dur);
      gain.connect(ctx.destination);
      const osc = ctx.createOscillator();
      osc.type = n.wave ?? "sine";
      osc.frequency.setValueAtTime(n.hz, t0 + n.at);
      osc.connect(gain);
      osc.start(t0 + n.at);
      osc.stop(t0 + n.at + n.dur + 0.02);
    }
  } catch {
    // ses çalınamadı: hatırlatma sessiz de olsa görünür, kullanıcı akışı bozulmaz
  }
}
