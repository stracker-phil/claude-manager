import { useCallback } from "react";
import { type LaunchEvent } from "./api";
import { useLaunchEvents } from "./lib/useLaunchEvents";
import { useStore } from "./state/store";

export default function App() {
  const launchError = useStore((s) => s.launchError);
  const setLaunchError = useStore((s) => s.setLaunchError);
  const onLaunch = useCallback(
    (event: LaunchEvent) => {
      if (event.type === "error") setLaunchError(event.message);
    },
    [setLaunchError],
  );
  useLaunchEvents(onLaunch);
  return (
    <main>
      <h1>Claude Manager</h1>
      {launchError && <p role="alert">{launchError}</p>}
    </main>
  );
}
