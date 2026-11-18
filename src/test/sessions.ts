import type { SessionDetail, SessionList, SessionRow, TranscriptEntry } from "../api";

export const SESSION_ID = "session-notes-1";
export const OLDER_SESSION_ID = "session-notes-2";

export function sessionRow(patch: Partial<SessionRow> = {}): SessionRow {
  return { id: SESSION_ID, title: "Tidy the release notes", subtitle: "Tue 3 Mar, 14:05", amount: "≈ 52k", note: "42 min", ...patch };
}

/** Two past sessions of the demo project, newest first. */
export function sessionList(patch: Partial<SessionList> = {}): SessionList {
  return {
    rows: [
      sessionRow(),
      sessionRow({ id: OLDER_SESSION_ID, title: "Fix the broken link check", subtitle: "Mon 2 Mar, 09:30", amount: "≈ 18k", note: "" }),
    ],
    kept: "Claude Code keeps session logs for 30 days.",
    ...patch,
  };
}

export const promptEntry = (text: string, time = "14:05"): TranscriptEntry => ({ kind: "prompt", text, time });
export const answerEntry = (text: string): TranscriptEntry => ({ kind: "answer", text });
export const toolEntry = (name: string, summary: string, result: string): TranscriptEntry => ({ kind: "tool", name, summary, result });
export const compactionEntry = (amount: string): TranscriptEntry => ({ kind: "compaction", amount });

/** A past session whose donut and panel differ from the demo environment's (14k core instead of 16k). */
export function sessionDetail(patch: Partial<SessionDetail> = {}): SessionDetail {
  return {
    id: SESSION_ID,
    title: "Tidy the release notes",
    when: "Tue 3 Mar, 14:05 · 42 min",
    facts: [
      { label: "Model", value: "claude-opus-5-5" },
      { label: "Messages", value: "12" },
    ],
    start: [
      { category: "core", label: "Claude Code", amount: "14k" },
      { category: "contextFiles", label: "Context files", amount: "1.9k" },
    ],
    startTotal: "≈ 15.9k",
    entries: [
      promptEntry("Shorten the release notes."),
      answerEntry("I shortened them to three bullets."),
    ],
    leftOut: null,
    donut: [
      { category: "core", label: "Claude Code", amount: "14k", percent: "88%", start: 0, sweep: 0.88 },
      { category: "contextFiles", label: "Context files", amount: "1.9k", percent: "12%", start: 0.88, sweep: 0.12 },
    ],
    panel: {
      percent: "7.9%",
      caption: "at session start",
      bars: [{ label: "200k context", used: "7.9% used", segments: [{ category: "core", share: 0.07 }, { category: "contextFiles", share: 0.0095 }] }],
      windowNote: "The log shows a 200k window.",
      modelLine: "Model: claude-opus-5-5 · this session",
    },
    ...patch,
  };
}
