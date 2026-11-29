import { create } from "zustand";
import { availabilityGet, daymapToday, focusCurrent, profileGet, remindersList, settingsGet, tasksList } from "../shared/api";
import type { AvailabilityInfo, DayMap, DayProfile, FocusSession, Reminder, Settings, Task } from "../shared/types";

export type Screen = "today" | "reminders" | "memory" | "progress" | "settings";

interface AppStore {
  loaded: boolean;
  profile: DayProfile | null;
  tasks: Task[];
  daymap: DayMap | null;
  reminders: Reminder[];
  settings: Settings | null;
  focus: FocusSession | null;
  availability: AvailabilityInfo | null;
  redoOnboarding: boolean;
  screen: Screen;
  setRedoOnboarding: (v: boolean) => void;
  setSettings: (s: Settings) => void;
  /** Ayarlar kaydedilirken >0: refresh() iyimser kopyayı ezmez. */
  settingsSaving: number;
  beginSettingsSave: () => void;
  endSettingsSave: () => void;
  /** `force`: önbellekteki profili de yeniden okur (ör. yedekten geri yükleme sonrası). */
  refresh: (force?: boolean) => Promise<void>;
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
  focus: null,
  availability: null,
  redoOnboarding: false,
  screen: "today",
  setRedoOnboarding: (redoOnboarding) => set({ redoOnboarding }),
  setSettings: (settings) => set({ settings }),
  settingsSaving: 0,
  beginSettingsSave: () => set((s) => ({ settingsSaving: s.settingsSaving + 1 })),
  endSettingsSave: () => set((s) => ({ settingsSaving: s.settingsSaving - 1 })),
  refreshReminders: async () => set({ reminders: await remindersList() }),
  setScreen: (screen) => set({ screen }),
  refresh: async (force = false) => {
    const profile = (force ? null : get().profile) ?? (await profileGet());
    const [tasks, daymap, settings, focus, availability] = await Promise.all([tasksList(), profile ? daymapToday() : Promise.resolve(null), settingsGet(), focusCurrent(), availabilityGet()]);
    // Ayarlar ekranı o sırada kaydediyorsa (iyimser güncelleme) eski kopyayla ezme.
    set((s) => ({ loaded: true, profile, tasks, daymap, focus, availability, settings: s.settingsSaving > 0 ? s.settings : settings }));
  },
  setProfile: (profile) => set({ profile }),
}));
