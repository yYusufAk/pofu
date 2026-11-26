import type {
  DayMap,
  DayProfile,
  NewTask,
  PopupActionKind,
  PopupOutcome,
  NewReminder,
  PopupPayload,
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
export const taskDelete = (id: string) => call<void>("task_delete", { id });

export const profileGet = () => call<DayProfile | null>("profile_get");
export const profileSave = (input: ProfileInput) => call<DayProfile>("profile_save", { input });
export const daymapToday = () => call<DayMap>("daymap_today");

export const settingsGet = () => call<Settings>("settings_get");
export const settingsSave = (settings: Settings) => call<void>("settings_save", { settings });
export const autostartEnable = () => call<void>("autostart_enable");
export const autostartIsEnabled = () => call<boolean>("autostart_is_enabled");

export const popupAction = (taskId: string, action: PopupActionKind, snooze?: SnoozeChoice) =>
  call<PopupOutcome>("popup_action", { taskId, action, snooze: snooze ?? null });
export const popupSaveFirstStep = (taskId: string, step: string) => call<void>("popup_save_first_step", { taskId, step });
export const popupClose = () => call<void>("popup_close");
export const popupCurrent = () => call<PopupPayload | null>("popup_current");
export const devTriggerNow = () => call<void>("dev_trigger_now");

export const remindersList = () => call<Reminder[]>("reminders_list");
export const reminderCreate = (input: NewReminder) => call<Reminder>("reminder_create", { input });
export const reminderUpdate = (id: string, patch: ReminderPatch) => call<Reminder>("reminder_update", { id, patch });
export const reminderSetPaused = (id: string, paused: boolean) => call<Reminder>("reminder_set_paused", { id, paused });
export const reminderDelete = (id: string) => call<void>("reminder_delete", { id });
export const reminderPreview = (rule: Rule) => call<number[]>("reminder_preview", { rule });
export const popupReminderAction = (reminderId: string, action: ReminderAction) =>
  call<void>("popup_reminder_action", { reminderId, action });

export const onPopupShow = (cb: (p: PopupPayload) => void) => on<PopupPayload>("popup:show", cb);
export const onTasksChanged = (cb: () => void) => on<null>("tasks:changed", () => cb());
export const onQuickAddFocus = (cb: () => void) => on<null>("quickadd:focus", () => cb());
export const onRemindersChanged = (cb: () => void) => on<null>("reminders:changed", () => cb());

export const runningInTauri = isTauri;
