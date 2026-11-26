import { create } from "zustand";
import { daymapToday, profileGet, remindersList, tasksList } from "../shared/api";
import type { DayMap, DayProfile, Reminder, Task } from "../shared/types";

export type Screen = "today" | "reminders" | "memory";

interface AppStore {
  loaded: boolean;
  profile: DayProfile | null;
  tasks: Task[];
  daymap: DayMap | null;
  reminders: Reminder[];
  screen: Screen;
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
  screen: "today",
  refreshReminders: async () => set({ reminders: await remindersList() }),
  setScreen: (screen) => set({ screen }),
  refresh: async () => {
    const profile = get().profile ?? (await profileGet());
    const [tasks, daymap] = await Promise.all([tasksList(), profile ? daymapToday() : Promise.resolve(null)]);
    set({ loaded: true, profile, tasks, daymap });
  },
  setProfile: (profile) => set({ profile }),
}));
