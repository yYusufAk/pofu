import { create } from "zustand";
import { daymapToday, profileGet, tasksList } from "../shared/api";
import type { DayMap, DayProfile, Task } from "../shared/types";

interface AppStore {
  loaded: boolean;
  profile: DayProfile | null;
  tasks: Task[];
  daymap: DayMap | null;
  refresh: () => Promise<void>;
  setProfile: (p: DayProfile) => void;
}

export const useApp = create<AppStore>((set, get) => ({
  loaded: false,
  profile: null,
  tasks: [],
  daymap: null,
  refresh: async () => {
    const profile = get().profile ?? (await profileGet());
    const [tasks, daymap] = await Promise.all([tasksList(), profile ? daymapToday() : Promise.resolve(null)]);
    set({ loaded: true, profile, tasks, daymap });
  },
  setProfile: (profile) => set({ profile }),
}));
