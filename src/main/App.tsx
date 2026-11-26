import { useEffect } from "react";
import { onTasksChanged } from "../shared/api";
import { applyTheme } from "../shared/theme";
import Nav from "./components/Nav";
import PofuGallery from "./PofuGallery";
import PofuWalker from "../shared/PofuWalker";
import Memory from "./screens/Memory";
import Onboarding from "./screens/Onboarding";
import Progress from "./screens/Progress";
import Reminders from "./screens/Reminders";
import SettingsScreen from "./screens/Settings";
import Today from "./screens/Today";
import { useApp } from "./store";

export default function App() {
  const { loaded, profile, refresh, screen, settings, redoOnboarding } = useApp();

  useEffect(() => applyTheme(settings?.theme), [settings?.theme]);

  useEffect(() => {
    void refresh();
    const un = onTasksChanged(() => void refresh());
    const tick = setInterval(() => void refresh(), 60_000);
    return () => {
      void un.then((f) => f());
      clearInterval(tick);
    };
  }, [refresh]);

  if (import.meta.env.DEV && window.location.hash === "#pofu") return <PofuGallery />;
  if (!loaded) return null;
  if (!profile || redoOnboarding) return <Onboarding />;

  return (
    <div className="flex h-screen">
      <Nav />
      <main className="flex-1 overflow-y-auto">
        {screen === "reminders" ? (
          <Reminders />
        ) : screen === "memory" ? (
          <Memory />
        ) : screen === "progress" ? (
          <Progress />
        ) : screen === "settings" ? (
          <SettingsScreen />
        ) : (
          <>
            <Today />
            {(settings?.mascotEnabled ?? true) && (
              <div className="pointer-events-none fixed inset-x-0 bottom-3 left-[72px] mx-auto max-w-[680px] px-8">
                <PofuWalker size={60} />
              </div>
            )}
          </>
        )}
      </main>
    </div>
  );
}
