import type {
  AvailabilityInfo,
  BackupInfo,
  Card,
  Deck,
  DayMap,
  DeckCounts,
  FocusAnswer,
  FocusSession,
  NewCard,
  Rating,
  DayProfile,
  NewTask,
  PopupActionKind,
  PopupOutcome,
  NewReminder,
  PopupPayload,
  ProgressSummary,
  ProfileInput,
  Reminder,
  ReminderAction,
  ReminderPatch,
  Rule,
  Settings,
  SnoozeChoice,
  Task,
  TaskPatch,
} from "./types";
import { fakeBackend } from "./fakeBackend";

type Unlisten = () => void;

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri) return fakeBackend.invoke<T>(cmd, args);
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

async function on<T>(event: string, cb: (payload: T) => void): Promise<Unlisten> {
  if (!isTauri) return fakeBackend.listen<T>(event, cb);
  const { listen } = await import("@tauri-apps/api/event");
  return listen<T>(event, (e) => cb(e.payload));
}

export const tasksList = () => call<Task[]>("tasks_list");
export const taskCreate = (input: NewTask) => call<Task>("task_create", { input });
export const taskUpdate = (id: string, patch: TaskPatch) => call<Task>("task_update", { id, patch });
export const taskComplete = (id: string) => call<Task>("task_complete", { id });
export const taskReopen = (id: string) => call<Task>("task_reopen", { id });
export const tasksArchive = (before: number, limit = 40) => call<Task[]>("tasks_archive", { before, limit });
/** Görevin toplam süresini ayarlar (üstüne eklemez). */
export const taskSetTime = (id: string, minutes: number) => call<void>("task_set_time", { id, minutes });
export const taskDelete = (id: string) => call<void>("task_delete", { id });

export const profileGet = () => call<DayProfile | null>("profile_get");
export const profileSave = (input: ProfileInput) => call<DayProfile>("profile_save", { input });
export const daymapToday = () => call<DayMap>("daymap_today");

export const settingsGet = () => call<Settings>("settings_get");
export const settingsSave = (settings: Settings) => call<void>("settings_save", { settings });
export const learnReset = () => call<void>("learn_reset");
export const settingsSetTyped = (on: boolean) => call<void>("settings_set_typed", { on });
export const autostartEnable = () => call<void>("autostart_enable");
export const autostartIsEnabled = () => call<boolean>("autostart_is_enabled");
export const autostartDisable = () => call<void>("autostart_disable");
export const profileSetTimes = (wakeMin: number, sleepMin: number) => call<DayProfile>("profile_set_times", { wakeMin, sleepMin });

export const popupAction = (taskId: string, action: PopupActionKind, snooze?: SnoozeChoice, focusMinutes?: number) =>
  call<PopupOutcome>("popup_action", { taskId, action, snooze: snooze ?? null, focusMinutes: focusMinutes ?? null });
export const popupSaveFirstStep = (taskId: string, step: string) => call<void>("popup_save_first_step", { taskId, step });
export const popupClose = () => call<void>("popup_close");
export const popupStartReview = () => call<void>("popup_start_review");

export const focusCurrent = () => call<FocusSession | null>("focus_current");
/** `minutes` verilmezse ayardaki süre; 0 = serbest. */
export const focusStart = (taskId: string | null, minutes?: number) => call<FocusSession>("focus_start", { taskId, minutes: minutes ?? null });
export const focusTogglePause = () => call<FocusSession | null>("focus_toggle_pause");
export const focusEnd = (done: boolean) => call<void>("focus_end", { done });
export const focusCheckin = (sessionId: string, answer: FocusAnswer) => call<void>("focus_checkin", { sessionId, answer });
export const onFocusChanged = (cb: () => void) => on<null>("focus:changed", () => cb());

export const ritualMorningSave = (ids: string[]) => call<void>("ritual_morning_save", { ids });
export const ritualEveningSave = (taskId: string | null, firstStep: string, whenWhere: string) =>
  call<void>("ritual_evening_save", { taskId, firstStep, whenWhere });
export const ritualAnswer = (answer: "later" | "skip") => call<void>("ritual_answer", { answer });
export const taskPick = (id: string, on: boolean) => call<Task>("task_pick", { id, on });

export const popupCurrent = () => call<PopupPayload | null>("popup_current");
export const devTriggerNow = () => call<void>("dev_trigger_now");

export const remindersList = () => call<Reminder[]>("reminders_list");
export const reminderCreate = (input: NewReminder) => call<Reminder>("reminder_create", { input });
export const reminderUpdate = (id: string, patch: ReminderPatch) => call<Reminder>("reminder_update", { id, patch });
export const reminderSetPaused = (id: string, paused: boolean) => call<Reminder>("reminder_set_paused", { id, paused });
export const reminderDelete = (id: string) => call<void>("reminder_delete", { id });
export const reminderPreview = (rule: Rule) => call<number[]>("reminder_preview", { rule });
export const popupReminderAction = (reminderId: string, action: ReminderAction, nudgeId?: string) =>
  call<void>("popup_reminder_action", { reminderId, action, nudgeId: nudgeId ?? null });

export const onPopupShow = (cb: (p: PopupPayload) => void) => on<PopupPayload>("popup:show", cb);
export const onSettingsChanged = (cb: () => void) => on<null>("settings:changed", () => cb());
export const onTasksChanged = (cb: () => void) => on<null>("tasks:changed", () => cb());
export const onQuickAddFocus = (cb: () => void) => on<null>("quickadd:focus", () => cb());
export const cardsList = (query?: string) => call<Card[]>("cards_list", { query: query ?? null });
export const cardsCounts = (deck?: string | null) => call<DeckCounts>("cards_counts", { deck: deck ?? null });
export const cardCreate = (input: NewCard) => call<Card[]>("card_create", { input });
export const cardsCreateMany = (inputs: NewCard[]) => call<number>("cards_create_many", { inputs });
export const cardUpdate = (id: string, front: string, back: string | null) => call<Card>("card_update", { id, front, back });
export const cardDelete = (id: string) => call<void>("card_delete", { id });
export const reviewAnswer = (cardId: string, rating: Rating) =>
  call<{ card: Card; previews: [number, number, number, number] }>("review_answer", { cardId, rating });
export const reviewStartNow = (deck?: string | null, practice = false) => call<void>("review_start_now", { deck: deck ?? null, practice });
export const reviewPracticeAnswer = (cardId: string, rating: Rating) => call<void>("review_practice_answer", { cardId, rating });
export const cardsImport = (text: string, format: "csv" | "ankiTxt", deck?: string | null) => call<number>("cards_import", { text, format, deck: deck ?? null });
export const decksList = () => call<Deck[]>("decks_list");
export const deckCreate = (name: string) => call<string>("deck_create", { name });
export const deckRename = (old: string, name: string) => call<string>("deck_rename", { old, name });
export const deckDelete = (name: string) => call<void>("deck_delete", { name });
export const deckSetExam = (name: string, day: string | null) => call<void>("deck_set_exam", { name, day });
export const cardSetDeck = (id: string, deck: string) => call<Card>("card_set_deck", { id, deck });
export const cardsExportCsv = () => call<string>("cards_export_csv");
export const backupJson = () => call<string>("backup_json");
export const backupsList = () => call<BackupInfo[]>("backups_list");
export const backupNow = () => call<BackupInfo[]>("backup_now");
export const backupRestore = (name: string) => call<void>("backup_restore", { name });
export const backupRestoreJson = (text: string) => call<void>("backup_restore_json", { text });
export const backupOpenFolder = () => call<void>("backup_open_folder");
export const onBackupsChanged = (cb: () => void) => on<null>("backups:changed", () => cb());
export const onDataRestored = (cb: () => void) => on<null>("data:restored", () => cb());
export const progressSummary = () => call<ProgressSummary>("progress_summary");
export const onCardsChanged = (cb: () => void) => on<null>("cards:changed", () => cb());

export const onRemindersChanged = (cb: () => void) => on<null>("reminders:changed", () => cb());

export const availabilityGet = () => call<AvailabilityInfo>("availability_get");
/** Dakika, ya da saate kadar (gün içi dakika); ikisi de yoksa bugün boyunca. */
export const muteSet = (minutes?: number, until?: number) => call<number>("mute_set", { minutes: minutes ?? null, until: until ?? null });
export const muteClear = () => call<void>("mute_clear");
export const popupBusy = (minutes?: number) => call<void>("popup_busy", { minutes: minutes ?? null });

/** Windows'un yerleşik İngilizce sesiyle okur; boş metin okumayı keser. İngilizce ses yoksa hata verir. */
export const speakEnglish = (text: string) => call<void>("speak_english", { text });

export const runningInTauri = isTauri;
