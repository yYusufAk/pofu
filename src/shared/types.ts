export type Difficulty = "easy" | "medium" | "hard";
export type TaskStatus = "open" | "done";
export type Intensity = "calm" | "balanced" | "insistent";
export type Chronotype = "definitelyMorning" | "moderatelyMorning" | "neither" | "moderatelyEvening" | "definitelyEvening";
export type Window = "warmUp" | "peak" | "neutral" | "dip" | "secondWind" | "windDown" | "quiet";
export type SnoozeChoice = "min10" | "min30" | "evening" | "tomorrowPeak" | "notToday";
export type PopupActionKind = "done" | "started" | "snooze" | "notToday" | "delete";

export interface Task {
  id: string;
  title: string;
  difficulty: Difficulty;
  dueAt: number | null;
  firstStep: string | null;
  why: string | null;
  whenWhere: string | null;
  status: TaskStatus;
  snoozeCount: number;
  snoozedUntil: number | null;
  startedAt: number | null;
  parentId: string | null;
  createdAt: number;
  updatedAt: number;
  completedAt: number | null;
  /** "Günün en önemli 3 işi": seçildiği uyanık gün (YYYY-AA-GG) ve sırası. */
  pickedDay: string | null;
  pickedRank: number | null;
  /** Toplam çalışılan dakika (sayaç + elle girilen). */
  workedMin: number;
}

export type FocusPhase = "work" | "break";
export type FocusAnswer = "done" | "doneFree" | "continue" | "break" | "stop";

export interface FocusSession {
  id: string;
  taskId: string | null;
  title: string;
  phase: FocusPhase;
  startedAt: number;
  /** 0 = serbest. */
  plannedSecs: number;
  pausedAt: number | null;
  pausedSecs: number;
}

export interface WaitingReminder {
  nudgeId: string;
  reminder: Reminder;
  fireAt: number;
}

export type BackupKind = "auto" | "manual" | "before";

export interface BackupInfo {
  name: string;
  kind: BackupKind;
  createdAt: number;
  size: number;
}

export interface NewTask {
  title: string;
  difficulty: Difficulty;
  dueAt: number | null;
}

export interface TaskPatch {
  title?: string;
  difficulty?: Difficulty;
  dueAt?: number | null;
  firstStep?: string | null;
  why?: string | null;
  whenWhere?: string | null;
}

export interface DayProfile {
  wakeMin: number;
  sleepMin: number;
  rmeqScore: number;
  chronotype: Chronotype;
  /** Cevaplardan öğrenilmiş zirve kayması (dakika). */
  learnedShiftMin: number;
}

export interface ProfileInput {
  wakeMin: number;
  sleepMin: number;
  rmeqAnswers: [number, number, number, number, number];
}

export interface Settings {
  intensity: Intensity;
  soundEnabled: boolean;
  quietUntil: number | null;
  newPerDay: number;
  mascotEnabled: boolean;
  theme: Theme;
  focusOnStart: boolean;
  /** Dakika; 0 = serbest. */
  focusMin: number;
  breakMin: number;
  morningPlan: boolean;
  eveningClose: boolean;
  welcomeSummary: boolean;
  typedAnswers: boolean;
  learnHours: boolean;
  /** Haftalık dolu saatler. */
  busy: BusyRange[];
  busyOffUntil: number | null;
}

/** `day` 0 = Pazartesi; [from, to) dakika. */
export interface BusyRange {
  day: number;
  from: number;
  to: number;
}

export interface AvailabilityInfo {
  /** Bu ana kadar hatırlatma gelmez; null = müsait. */
  until: number | null;
  source: "manual" | "schedule" | null;
}

export type Theme = "system" | "light" | "dark";

export interface WindowSpan {
  window: Window;
  start: number;
  end: number;
}

export interface DayMap {
  wakeMin: number;
  spans: WindowSpan[];
  current: Window;
  minutesSinceWake: number;
}

export interface PopupPayload {
  nudgeId: string;
  item: PopupItem;
  soundEnabled: boolean;
  mascotEnabled: boolean;
  theme: Theme;
}

export interface PopupOutcome {
  offerBreakdown: boolean;
}

export type Rule =
  | { type: "interval"; everyMin: number; fromMin: number; toMin: number; days: number }
  | { type: "weekly"; days: number; times: number[] }
  | { type: "monthlyDay"; day: number; time: number }
  | { type: "monthlyLast"; time: number }
  | { type: "monthlyNthWeekday"; nth: number; weekday: number; time: number }
  | { type: "yearly"; month: number; day: number; time: number }
  | { type: "goal"; perWeek: number }
  | { type: "once"; year: number; month: number; day: number; time: number };

export interface Reminder {
  id: string;
  title: string;
  rule: Rule;
  flexMin: number | null;
  paused: boolean;
  nextFireAt: number | null;
  snoozedUntil: number | null;
  skippedDay: string | null;
  createdAt: number;
  updatedAt: number;
}

export interface NewReminder {
  title: string;
  rule: Rule;
  flexMin: number | null;
}

export interface ReminderPatch {
  title?: string;
  rule?: Rule;
  flexMin?: number | null;
}

export type ReminderAction = "done" | "snooze5" | "snooze10" | "skipToday";

export type CardKind = "qa" | "exposure";
export type CardState = "new" | "learning" | "review" | "relearning";
export type Rating = "again" | "hard" | "good" | "easy";

export interface Card {
  id: string;
  kind: CardKind;
  front: string;
  back: string | null;
  pairId: string | null;
  deck: string;
  state: CardState;
  stability: number | null;
  difficulty: number | null;
  dueAt: number | null;
  lastReviewAt: number | null;
  reps: number;
  lapses: number;
  createdAt: number;
  updatedAt: number;
}

export interface NewCard {
  kind: CardKind;
  front: string;
  back: string | null;
  reverse: boolean;
  /** Kategori; boşsa "Genel". */
  deck?: string | null;
}

export interface Deck {
  name: string;
  total: number;
  due: number;
  fresh: number;
  /** Sınav günü (YYYY-AA-GG); geçmiş olabilir. */
  examDay: string | null;
  exam: ExamInfo | null;
}

export interface ExamInfo {
  /** 0 = bugün. */
  daysLeft: number;
  /** Şu an sınav olsa hatırlanacak oran (0–1). */
  readiness: number;
  newGoal: number;
  newLeft: number;
}

export interface DeckCounts {
  due: number;
  newAvailable: number;
  total: number;
}

export type PopupItem =
  | { kind: "task"; task: Task }
  | { kind: "reminder"; reminder: Reminder }
  | { kind: "review"; cards: Card[]; previews: [number, number, number, number][]; short: boolean; typed: boolean; practice: boolean }
  | { kind: "focus"; session: FocusSession; minutes: number; focusMin: number; breakMin: number }
  | { kind: "morning"; tasks: Task[]; picked: string[] }
  | { kind: "evening"; done: string[]; cards: number; focusMin: number; tasks: Task[] }
  | { kind: "welcome"; reminders: WaitingReminder[]; task: Task | null; cards: number };

export interface ProgressSummary {
  weekTasksDone: number;
  weekRemindersDone: number;
  weekReviews: number;
  weekFocusMin: number;
  todayWorkMin: number;
  weekWorkDays: number[];
  workHours: number[];
  topTasks: { title: string; minutes: number }[];
  activeDaysWeek: number;
  activeDaysMask: number;
  hours: number[];
  retention30d: number | null;
  reviews30d: number;
  cardsTotal: number;
}
