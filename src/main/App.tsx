import { AnimatePresence, motion } from "motion/react";
import { soft } from "../shared/motion";
import { useEffect } from "react";
import { onDataRestored, onFocusChanged, onSettingsChanged, onTasksChanged } from "../shared/api";
import { applyTheme } from "../shared/theme";
import Nav from "./components/Nav";
import TitleBar from "./components/TitleBar";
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
    const others = [onFocusChanged(() => void refresh()), onSettingsChanged(() => void refresh(true)), onDataRestored(() => void refresh(true))];
    const tick = setInterval(() => void refresh(), 60_000);
    return () => {
      void un.then((f) => f());
      for (const o of others) void o.then((f) => f());
      clearInterval(tick);
    };
  }, [refresh]);

  if (import.meta.env.DEV && window.location.hash === "#pofu") return <PofuGallery />;
  let content: React.ReactNode = null;
  let key = "loading";
  if (!loaded) content = null;
  else if (!profile || redoOnboarding) {
    key = "onboarding";
    content = <Onboarding />;
  } else {
    key = screen;
    content = (
      <div className="flex h-full">
        <Nav />
        <main className="relative flex-1 overflow-y-auto">
          {/* Ekranlar arası yumuşak geçiş: kısa solma + çok hafif yükselme (abartısız). */}
          <AnimatePresence mode="wait" initial={false}>
            <motion.div
              key={screen}
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={soft(0.22)}
            >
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
                  {/* ekranın içinde: Bugün ile birlikte solup belirir */}
                  {(settings?.mascotEnabled ?? true) && (
                    <div className="pointer-events-none fixed inset-x-0 bottom-3 left-[72px] mx-auto max-w-[680px] px-8">
                      <PofuWalker size={60} />
                    </div>
                  )}
                </>
              )}
            </motion.div>
          </AnimatePresence>
        </main>
      </div>
    );
  }

  return (
    <div className="flex h-screen flex-col overflow-hidden">
      <TitleBar />
      <div className="min-h-0 flex-1" data-screen={key}>
        {content}
      </div>
    </div>
  );
}
