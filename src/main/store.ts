import { create } from "zustand";
import { daymapToday, profileGet, remindersList, settingsGet, tasksList } from "../shared/api";
import type { DayMap, DayProfile, Reminder, Settings, Task } from "../shared/types";

export type Screen = "today" | "reminders" | "memory" | "progress" | "settings";

interface AppStore {
  loaded: boolean;
  profile: DayProfile | null;
  tasks: Task[];
  daymap: DayMap | null;
  reminders: Reminder[];
  settings: Settings | null;
  redoOnboarding: boolean;
  screen: Screen;
  setRedoOnboarding: (v: boolean) => void;
  setSettings: (s: Settings) => void;
  refresh: () => Promise<void>;
  refreshReminders: () => Promise<void>;
  setProfile: (p: DayProfile) => void;
  setScreen: (s: Screen) => void;
}

export const useApp = create<AppStore>((set, get) => ({
  loaded: false,
  profile: null,
  tasks: [],
  daymap: null,
  reminders: [],
  settings: null,
  redoOnboarding: false,
  screen: "today",
  setRedoOnboarding: (redoOnboarding) => set({ redoOnboarding }),
  setSettings: (settings) => set({ settings }),
  refreshReminders: async () => set({ reminders: await remindersList() }),
  setScreen: (screen) => set({ screen }),
  refresh: async () => {
    const profile = get().profile ?? (await profileGet());
    const [tasks, daymap, settings] = await Promise.all([tasksList(), profile ? daymapToday() : Promise.resolve(null), settingsGet()]);
    set({ loaded: true, profile, tasks, daymap, settings });
  },
  setProfile: (profile) => set({ profile }),
}));
