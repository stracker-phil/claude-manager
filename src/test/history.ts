import type { HistoryEntry, HistoryInfo } from "../api";

/** A history entry for the Release Notes skill; `patch` overrides any field. */
export function historyEntry(patch: Partial<HistoryEntry> = {}): HistoryEntry {
  return {
    id: "1763388300000-a1b2c3d4",
    time: 1763388300000,
    when: "17 Nov 2026, 14:05",
    summary: "Save Release Notes",
    change: "Saved",
    others: 0,
    ...patch,
  };
}

/** What the history keeps, as Settings → Privacy & Data shows it. */
export function historyInfo(patch: Partial<HistoryInfo> = {}): HistoryInfo {
  return { entries: 12, text: "12 changes kept · the last 200, for 30 days", ...patch };
}
