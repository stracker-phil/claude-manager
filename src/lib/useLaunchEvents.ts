import { useEffect } from "react";
import { api, toAppError, type LaunchEvent } from "../api";

/**
 * Hands each launch event to `onEvent`: the ones Rust held until the page listened, then each later one.
 * Pass a stable `onEvent` (`useCallback`): a new one subscribes again.
 */
export function useLaunchEvents(onEvent: (event: LaunchEvent) => void) {
  useEffect(() => {
    // A mount that is already cleaned up (StrictMode) neither handles events nor asks for the held ones.
    let live = true;
    const failed = (e: unknown) => void api.logError(`Listening for launch events failed: ${toAppError(e).message}`);
    const stopListening = api.on("launch", (event) => {
      if (live) onEvent(event);
    });
    stopListening.then(() => (live ? api.launchListen() : undefined)).catch(failed);
    return () => {
      live = false;
      void stopListening.then((stop) => stop()).catch(() => {});
    };
  }, [onEvent]);
}
