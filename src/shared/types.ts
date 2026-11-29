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
}

export interface DeckCounts {
  due: number;
  newAvailable: number;
  total: number;
}

export type PopupItem =
  | { kind: "task"; task: Task }
  | { kind: "reminder"; reminder: Reminder }
  | { kind: "review"; cards: Card[]; previews: [number, number, number, number][] };

export interface ProgressSummary {
  weekTasksDone: number;
  weekRemindersDone: number;
  weekReviews: number;
  activeDaysWeek: number;
  activeDaysMask: number;
  hours: number[];
  retention30d: number | null;
  reviews30d: number;
  cardsTotal: number;
}
