import { useEffect } from "react";
import { api } from "../api";
import { useStore } from "../state/store";

/** Shows how each Launch Claude Code went, however it was run (toolbar, menu, key or palette), as a toast. */
export function useClaudeLaunched() {
  useEffect(() => {
    const stop = api.on("claude_launched", ({ ok, message }) => useStore.getState().toast(ok ? "success" : "error", message));
    return () => void stop.then((unlisten) => unlisten());
  }, []);
}
