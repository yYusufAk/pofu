import { useEffect } from "react";
import { onTasksChanged } from "../shared/api";
import Nav from "./components/Nav";
import PofuGallery from "./PofuGallery";
import Memory from "./screens/Memory";
import Onboarding from "./screens/Onboarding";
import Reminders from "./screens/Reminders";
import Today from "./screens/Today";
import { useApp } from "./store";

export default function App() {
  const { loaded, profile, refresh, screen } = useApp();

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
  if (!profile) return <Onboarding />;

  return (
    <div className="flex h-screen">
      <Nav />
      <main className="flex-1 overflow-y-auto">
        {screen === "reminders" ? <Reminders /> : screen === "memory" ? <Memory /> : <Today />}
      </main>
    </div>
  );
}
