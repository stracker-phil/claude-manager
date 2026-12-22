import { useListen } from "@burrow/ui";
import { useCallback } from "react";
import { api, type EventName, type EventPayloads } from "../api";

/** Calls the latest `handler` for each of Rust's `event`s while mounted. */
export function useApiEvent<E extends EventName>(event: E, handler: (payload: EventPayloads[E]) => void) {
  const subscribe = useCallback((listener: (payload: EventPayloads[E]) => void) => api.on(event, listener), [event]);
  useListen(subscribe, handler);
}
