// Tarayıcıda (Tauri olmadan) arayüzü geliştirmek ve ekran görüntüsü almak için bellek içi sahte arka uç.
import type { BackupInfo, Card, FocusSession, PopupItem, PopupPayload, DayMap, Deck, DayProfile, NewCard, NewReminder, NewTask, Reminder, Settings, Task, TaskPatch, Window, WindowSpan } from "./types";

type Listener = (payload: unknown) => void;

const listeners = new Map<string, Set<Listener>>();
const now = () => Math.floor(Date.now() / 1000);

let tasks: Task[] = [];
let reminders: Reminder[] = [];
let focus: FocusSession | null = null;
const localDay = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const exams: Record<string, string | null> = {};
let backups: BackupInfo[] = [];
let cards: Card[] = [];
let decks: string[] = ["Genel", "İngilizce", "Ders"];
const fold = (s: string) => s.replace(/[İIı]/g, "i").toLowerCase();
function ensureDeck(raw?: string | null): string {
  const name = raw?.trim().replace(/\s+/g, " ").slice(0, 40);
  if (!name) return "Genel";
  const found = decks.find((d) => fold(d) === fold(name));
  if (found) return found;
  decks = [...decks, name];
  return name;
}
// Tarayıcı önizlemesinde ?demo ile onboarding atlanır (sadece sahte arka uç).
let profile: DayProfile | null =
  typeof location !== "undefined" && location.search.includes("demo") ? { wakeMin: 480, sleepMin: 1440, rmeqScore: 14, chronotype: "neither", learnedShiftMin: 60 } : null;
let settings: Settings = { intensity: "insistent", soundEnabled: true, quietUntil: null, newPerDay: 15, mascotEnabled: true, theme: "system", focusOnStart: true, focusMin: 25, breakMin: 5, morningPlan: true, eveningClose: true, welcomeSummary: true, typedAnswers: false, learnHours: true, busy: [], busyOffUntil: null };

function emit(event: string, payload: unknown = null) {
  listeners.get(event)?.forEach((l) => l(payload));
}

function makeTask(input: NewTask): Task {
  const t = now();
  return {
    id: crypto.randomUUID(),
    title: input.title.trim().slice(0, 300),
    difficulty: input.difficulty,
    dueAt: input.dueAt,
    firstStep: null,
    why: null,
    whenWhere: null,
    status: "open",
    snoozeCount: 0,
    snoozedUntil: null,
    startedAt: null,
    parentId: null,
    createdAt: t,
    updatedAt: t,
    completedAt: null,
    pickedDay: null,
    pickedRank: null,
    workedMin: 0,
  };
}

function find(id: string): Task {
  const t = tasks.find((x) => x.id === id);
  if (!t) throw new Error(`bulunamadı: ${id}`);
  return t;
}

function fakeDayMap(p: DayProfile): DayMap {
  const len = (p.sleepMin - p.wakeMin + 1440) % 1440;
  const raw: [Window, number, number][] = [
    ["warmUp", 0, 90],
    ["neutral", 90, 150],
    ["peak", 150, 330],
    ["neutral", 330, 420],
    ["dip", 420, 540],
    ["secondWind", 540, 720],
    ["neutral", 720, len - 120],
    ["windDown", len - 120, len],
  ];
  const spans: WindowSpan[] = raw.filter(([, s, e]) => e > s).map(([window, start, end]) => ({ window, start, end }));
  const d = new Date();
  const since = (d.getHours() * 60 + d.getMinutes() - p.wakeMin + 1440) % 1440;
  const current = spans.find((s) => since >= s.start && since < s.end)?.window ?? "quiet";
  return { wakeMin: p.wakeMin, spans, current, minutesSinceWake: since };
}

/** Tarayıcı önizlemesi: popup.html#morning, #evening, #welcome, #focus, #break, #review, #typed, #short ile her kart görülebilir. */
function fakePopup(): PopupPayload | null {
  if (typeof location === "undefined") return null;
  const kind = location.hash.slice(1);
  const t = now();
  const demo = (title: string, dueAt: number | null = null): Task => ({ ...makeTask({ title, difficulty: "medium", dueAt }) });
  if (tasks.length === 0) tasks = [demo("Rapor taslağını bitir", t + 5 * 3600), demo("Biyoloji 3. ünite notlarını çıkar"), demo("Anneanneyi ara"), demo("Spor çantasını hazırla"), demo("Fatura öde", t + 2 * 86400)];
  const rem = (title: string, ago: number) => ({
    nudgeId: crypto.randomUUID(),
    fireAt: t - ago,
    reminder: { id: crypto.randomUUID(), title, rule: { type: "weekly" as const, days: 127, times: [540] }, flexMin: null, paused: false, nextFireAt: t + 86400, snoozedUntil: null, skippedDay: null, createdAt: t, updatedAt: t },
  });
  const session: FocusSession = { id: "s", taskId: tasks[0].id, title: tasks[0].title, phase: "work", startedAt: t - 1500, plannedSecs: 1500, pausedAt: null, pausedSecs: 0 };
  const cardsOf = () => [
    ...fakeCards({ kind: "qa", front: "procrastinate", back: "ertelemek / oyalanmak", reverse: false, deck: "İngilizce" }),
    ...fakeCards({ kind: "exposure", front: "Mitokondri hücrenin enerji santralidir.", back: null, reverse: false }),
    ...fakeCards({ kind: "qa", front: "Fotosentez nerede gerçekleşir?", back: "Kloroplast", reverse: false, deck: "Biyoloji" }),
  ];
  const previews = (n: number) => Array.from({ length: n }, () => [600, 86400, 3 * 86400, 14 * 86400] as [number, number, number, number]);
  const items: Record<string, () => PopupItem> = {
    task: () => ({ kind: "task", task: tasks[0] }),
    morning: () => ({ kind: "morning", tasks, picked: [tasks[1].id] }),
    evening: () => ({ kind: "evening", done: ["E-postaları yanıtla", "Market", "Ödev 2", "Sunum"], cards: 12, focusMin: 50, tasks }),
    welcome: () => ({ kind: "welcome", reminders: [rem("İlacını al", 5400), rem("Su iç", 1800), rem("Esneme molası", 600)], task: tasks[0], cards: 8 }),
    focus: () => ({ kind: "focus", session, minutes: 25, focusMin: 25, breakMin: 5 }),
    starter: () => ({ kind: "focus", session: { ...session, plannedSecs: 120 }, minutes: 2, focusMin: 25, breakMin: 5 }),
    break: () => ({ kind: "focus", session: { ...session, phase: "break", plannedSecs: 300 }, minutes: 5, focusMin: 25, breakMin: 5 }),
    review: () => ({ kind: "review", cards: cardsOf(), previews: previews(3), short: false, typed: false, practice: false }),
    short: () => ({ kind: "review", cards: cardsOf(), previews: previews(3), short: true, typed: false, practice: false }),
    typed: () => ({ kind: "review", cards: cardsOf(), previews: previews(3), short: false, typed: true, practice: false }),
  };
  const make = items[kind];
  return make ? { nudgeId: "fake", item: make(), soundEnabled: false, mascotEnabled: true, theme: "system" } : null;
}

function fakeCards(i: NewCard): Card[] {
  const t = now();
  const base = (front: string, back: string | null): Card => ({
    id: crypto.randomUUID(),
    kind: back ? "qa" : "exposure",
    front,
    back,
    pairId: null,
    deck: ensureDeck(i.deck),
    state: "new",
    stability: null,
    difficulty: null,
    dueAt: null,
    lastReviewAt: null,
    reps: 0,
    lapses: 0,
    createdAt: t,
    updatedAt: t,
  });
  const back = i.back?.trim() ? i.back.trim() : null;
  const first = base(i.front.trim(), back);
  return i.reverse && back ? [first, base(back, i.front.trim())] : [first];
}

const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
  tasks_list: () => tasks.filter((t) => t.status === "open" || (t.completedAt ?? 0) > now() - 86400),
  task_create: (a) => {
    const input = a.input as NewTask;
    if (!input.title.trim()) throw new Error("geçersiz: title");
    const t = makeTask(input);
    tasks = [...tasks, t];
    emit("tasks:changed");
    return t;
  },
  task_update: (a) => {
    const t = find(a.id as string);
    Object.assign(t, a.patch as TaskPatch, { updatedAt: now() });
    emit("tasks:changed");
    return t;
  },
  task_complete: (a) => {
    const t = find(a.id as string);
    Object.assign(t, { status: "done", completedAt: now() });
    emit("tasks:changed");
    return t;
  },
  task_reopen: (a) => {
    const t = find(a.id as string);
    Object.assign(t, { status: "open", completedAt: null });
    emit("tasks:changed");
    return t;
  },
  tasks_archive: () => [],
  task_set_time: (a) => {
    const t = find(a.id as string);
    t.workedMin = a.minutes as number;
    emit("tasks:changed");
  },
  task_delete: (a) => {
    tasks = tasks.filter((t) => t.id !== a.id);
    emit("tasks:changed");
  },
  profile_get: () => profile,
  profile_save: (a) => {
    const i = a.input as { wakeMin: number; sleepMin: number; rmeqAnswers: number[] };
    const score = i.rmeqAnswers.reduce((x, y) => x + y, 0);
    profile = { wakeMin: i.wakeMin, sleepMin: i.sleepMin, rmeqScore: score, chronotype: "neither", learnedShiftMin: 0 };
    return profile;
  },
  daymap_today: () => {
    if (!profile) throw new Error("bulunamadı: profil");
    return fakeDayMap(profile);
  },
  settings_get: () => settings,
  settings_save: (a) => {
    settings = a.settings as Settings;
  },
  learn_reset: () => {
    if (profile) profile = { ...profile, learnedShiftMin: 0 };
    emit("settings:changed");
  },
  settings_set_typed: (a) => {
    settings = { ...settings, typedAnswers: a.on as boolean };
    emit("settings:changed");
  },
  autostart_enable: () => undefined,
  autostart_is_enabled: () => false,
  autostart_disable: () => undefined,
  profile_set_times: (a) => {
    if (!profile) throw new Error("bulunamadı: profil");
    profile = { ...profile, wakeMin: a.wakeMin as number, sleepMin: a.sleepMin as number };
    return profile;
  },
  popup_action: () => ({ offerBreakdown: false }),
  popup_save_first_step: () => undefined,
  popup_close: () => undefined,
  popup_start_review: () => undefined,
  popup_current: () => fakePopup(),
  focus_current: () => focus,
  focus_start: (a) => {
    const task = tasks.find((x) => x.id === a.taskId);
    const minutes = (a.minutes as number | null) ?? settings.focusMin;
    focus = { id: crypto.randomUUID(), taskId: task?.id ?? null, title: task?.title ?? "Odak", phase: "work", startedAt: now(), plannedSecs: minutes * 60, pausedAt: null, pausedSecs: 0 };
    emit("focus:changed");
    emit("tasks:changed");
    return focus;
  },
  focus_toggle_pause: () => {
    if (focus) focus = focus.pausedAt ? { ...focus, pausedAt: null, pausedSecs: focus.pausedSecs + now() - focus.pausedAt } : { ...focus, pausedAt: now() };
    emit("focus:changed");
    return focus;
  },
  focus_end: () => {
    focus = null;
    emit("focus:changed");
  },
  focus_checkin: () => {
    focus = null;
    emit("focus:changed");
  },
  ritual_morning_save: (a) => {
    const ids = a.ids as string[];
    tasks = tasks.map((x) => ({ ...x, pickedDay: ids.includes(x.id) ? localDay() : x.pickedDay === localDay() ? null : x.pickedDay, pickedRank: ids.includes(x.id) ? ids.indexOf(x.id) + 1 : null }));
    emit("tasks:changed");
  },
  ritual_evening_save: () => undefined,
  ritual_answer: () => undefined,
  task_pick: (a) => {
    const x = find(a.id as string);
    const n = tasks.filter((y) => y.status === "open" && y.pickedDay === localDay()).length;
    if (a.on && n >= 3) throw new Error("geçersiz: picks full");
    Object.assign(x, { pickedDay: a.on ? localDay() : null, pickedRank: a.on ? n + 1 : null });
    emit("tasks:changed");
    return x;
  },
  dev_trigger_now: () => {
    const t = tasks.find((x) => x.status === "open");
    if (t) emit("popup:show", { nudgeId: "fake", item: { kind: "task", task: t } });
  },
  reminders_list: () => reminders,
  reminder_create: (a) => {
    const i = a.input as NewReminder;
    if (!i.title.trim()) throw new Error("geçersiz: title");
    const t = now();
    const r: Reminder = {
      id: crypto.randomUUID(),
      title: i.title.trim(),
      rule: i.rule,
      flexMin: i.flexMin,
      paused: false,
      nextFireAt: i.rule.type === "goal" ? null : i.rule.type === "once" ? new Date(i.rule.year, i.rule.month - 1, i.rule.day, 0, i.rule.time).getTime() / 1000 : t + 3600,
      snoozedUntil: null,
      skippedDay: null,
      createdAt: t,
      updatedAt: t,
    };
    reminders = [...reminders, r];
    emit("reminders:changed");
    return r;
  },
  reminder_update: (a) => {
    const r = reminders.find((x) => x.id === a.id);
    if (!r) throw new Error("bulunamadı");
    Object.assign(r, a.patch, { updatedAt: now() });
    emit("reminders:changed");
    return r;
  },
  reminder_set_paused: (a) => {
    const r = reminders.find((x) => x.id === a.id);
    if (!r) throw new Error("bulunamadı");
    r.paused = a.paused as boolean;
    emit("reminders:changed");
    return r;
  },
  reminder_delete: (a) => {
    reminders = reminders.filter((x) => x.id !== a.id);
    emit("reminders:changed");
  },
  reminder_preview: (a) => {
    const r = a.rule as { type: string; year: number; month: number; day: number; time: number };
    if (r.type === "goal") return [];
    if (r.type === "once") {
      const at = new Date(r.year, r.month - 1, r.day, 0, r.time).getTime() / 1000;
      if (at <= now()) throw new Error("rule: once in the past");
      return [at];
    }
    return [now() + 3600, now() + 7200, now() + 86400];
  },
  popup_reminder_action: () => undefined,
  cards_list: (a) => {
    const q = ((a.query as string | null) ?? "").toLowerCase();
    return cards.filter((c) => !q || c.front.toLowerCase().includes(q) || (c.back ?? "").toLowerCase().includes(q));
  },
  cards_counts: (a) => {
    const inDeck = cards.filter((c) => !a.deck || c.deck === a.deck);
    return { due: 0, newAvailable: Math.min(15, inDeck.filter((c) => c.state === "new").length), total: inDeck.length };
  },
  decks_list: (): Deck[] =>
    decks.map((name) => {
      const inDeck = cards.filter((c) => c.deck === name);
      const examDay = exams[name] ?? null;
      const daysLeft = examDay ? Math.round((new Date(`${examDay}T00:00`).getTime() - new Date(`${localDay()}T00:00`).getTime()) / 86_400_000) : -1;
      return {
        name,
        total: inDeck.length,
        due: 0,
        fresh: inDeck.filter((c) => c.state === "new").length,
        examDay,
        exam: daysLeft >= 0 ? { daysLeft, readiness: 0.64, newGoal: 6, newLeft: 4 } : null,
      };
    }),
  deck_set_exam: (a) => {
    exams[a.name as string] = a.day as string | null;
    emit("cards:changed");
  },
  deck_create: (a) => {
    const name = String(a.name).trim();
    if (!name || decks.some((d) => fold(d) === fold(name))) throw new Error("deck exists");
    const made = ensureDeck(name);
    emit("cards:changed");
    return made;
  },
  deck_rename: (a) => {
    const name = String(a.name).trim();
    if (a.old === "Genel" || !name || decks.some((d) => d !== a.old && fold(d) === fold(name))) throw new Error("deck rename");
    decks = decks.map((d) => (d === a.old ? name : d));
    cards = cards.map((c) => (c.deck === a.old ? { ...c, deck: name } : c));
    emit("cards:changed");
    return name;
  },
  deck_delete: (a) => {
    if (a.name === "Genel") throw new Error("default deck");
    decks = decks.filter((d) => d !== a.name);
    cards = cards.map((c) => (c.deck === a.name ? { ...c, deck: "Genel" } : c));
    emit("cards:changed");
  },
  card_set_deck: (a) => {
    const deck = ensureDeck(a.deck as string);
    const card = cards.find((c) => c.id === a.id)!;
    cards = cards.map((c) => (c.id === a.id || (card.pairId && c.pairId === card.pairId) ? { ...c, deck } : c));
    emit("cards:changed");
    return cards.find((c) => c.id === a.id);
  },
  card_create: (a) => {
    const made = fakeCards(a.input as NewCard);
    cards = [...made, ...cards];
    emit("cards:changed");
    return made;
  },
  cards_create_many: (a) => {
    const made = (a.inputs as NewCard[]).flatMap(fakeCards);
    cards = [...made, ...cards];
    emit("cards:changed");
    return made.length;
  },
  card_delete: (a) => {
    cards = cards.filter((c) => c.id !== a.id);
    emit("cards:changed");
  },
  review_start_now: () => undefined,
  cards_import: () => 0,
  cards_export_csv: () => "front,back\n",
  backup_json: () => "{}",
  backups_list: () => backups,
  backup_now: () => {
    backups = [{ name: `hadi-elle-${now()}.db`, kind: "manual", createdAt: now(), size: 84_000 }, ...backups];
    return backups;
  },
  backup_restore: () => emit("data:restored"),
  backup_restore_json: (a) => {
    if (!String(a.text).includes("Hadi")) throw new Error("geçersiz: backup: not a Hadi backup");
    emit("data:restored");
  },
  backup_open_folder: () => undefined,
  card_update: (a) => {
    cards = cards.map((c) => (c.id === a.id ? { ...c, front: a.front as string, back: (a.back as string | null) ?? null, kind: a.back ? "qa" : "exposure" } : c));
    emit("cards:changed");
    return cards.find((c) => c.id === a.id);
  },
  availability_get: () => ({ until: settings.quietUntil && settings.quietUntil > now() ? settings.quietUntil : null, source: settings.quietUntil ? "manual" : null }),
  mute_set: (a) => {
    settings = { ...settings, quietUntil: now() + ((a.minutes as number | null) ?? 180) * 60 };
    emit("settings:changed");
    return settings.quietUntil;
  },
  mute_clear: () => {
    settings = { ...settings, quietUntil: null };
    emit("settings:changed");
  },
  popup_busy: () => undefined,
  speak_english: () => {
    throw new Error("tarayıcıda yerleşik ses yok");
  },
  progress_summary: () => ({
    weekTasksDone: tasks.filter((t) => t.status === "done").length + 12,
    weekRemindersDone: 9,
    weekReviews: 86,
    weekFocusMin: 135,
    todayWorkMin: 95,
    weekWorkDays: [120, 45, 0, 180, 95, 0, 0],
    workHours: [0, 0, 0, 0, 0, 0, 0, 0, 10, 40, 75, 60, 20, 5, 15, 30, 45, 35, 20, 10, 5, 0, 0, 0],
    topTasks: [{ title: "Rapor taslağını bitir", minutes: 140 }, { title: "Biyoloji 3. ünite", minutes: 85 }],
    activeDaysWeek: 5,
    activeDaysMask: 0b0011011,
    hours: [0, 0, 0, 0, 0, 0, 0, 1, 3, 6, 9, 7, 3, 2, 2, 4, 5, 6, 4, 3, 2, 1, 0, 0],
    retention30d: 0.87,
    reviews30d: 312,
    cardsTotal: cards.length + 140,
  }),
};

export const fakeBackend = {
  async invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
    const h = handlers[cmd];
    if (!h) throw new Error(`fake: bilinmeyen komut ${cmd}`);
    return h(args) as T;
  },
  listen<T>(event: string, cb: (payload: T) => void): () => void {
    const set = listeners.get(event) ?? new Set();
    set.add(cb as Listener);
    listeners.set(event, set);
    return () => set.delete(cb as Listener);
  },
};
