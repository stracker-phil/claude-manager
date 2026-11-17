import { create } from "zustand";
import type { Draft, DraftCheck, DraftValue, EditForm, FieldError, Issue, PlanView, ReviewLayout } from "../api";

/** The item editor's state; UI only. Rust builds the form, checks the draft and plans the save. */
export interface EditorState {
  /** What the editor was opened with; `null` while reading. */
  form: EditForm | null;
  draft: Draft | null;
  /** The latest check of the draft: field errors and the cost change. */
  check: DraftCheck | null;
  /** The field error Rust refused the last save with, until the next check. */
  saveError: FieldError | null;
  /** The plan the review sheet shows. */
  review: PlanView | null;
  layout: ReviewLayout;
  /** A plan is being made or applied. */
  busy: boolean;

  open: (form: EditForm) => void;
  setDraft: (draft: Draft) => void;
  setCheck: (check: DraftCheck) => void;
  setSaveError: (error: FieldError) => void;
  close: () => void;
  showReview: (plan: PlanView | null) => void;
  setBusy: (busy: boolean) => void;
}

export const useEditor = create<EditorState>()((set) => ({
  form: null,
  draft: null,
  check: null,
  saveError: null,
  review: null,
  layout: "inline",
  busy: false,

  open: (form) => set({ form, draft: form.draft, check: form.check, saveError: null }),
  setDraft: (draft) => set({ draft }),
  setCheck: (check) => set({ check, saveError: null }),
  setSaveError: (saveError) => set({ saveError }),
  close: () => set({ form: null, draft: null, check: null, saveError: null, review: null, busy: false }),
  showReview: (review) => set({ review }),
  setBusy: (busy) => set({ busy }),
}));

/** The draft differs from what the editor opened with. */
export function isDirty(state: Pick<EditorState, "form" | "draft">): boolean {
  return !!state.form && !!state.draft && JSON.stringify(state.form.draft) !== JSON.stringify(state.draft);
}

/** The editor is open on the row `id`. */
export function isEditing(state: Pick<EditorState, "form">, id: string | undefined): boolean {
  return !!id && state.form?.id === id;
}

export type FieldErrors = Pick<EditorState, "check" | "saveError">;

/** The latest check's error for `field`, else the one the last save was refused with. */
export function errorFor({ check, saveError }: FieldErrors, field: string): FieldError | undefined {
  return check?.errors.find((error) => error.field === field) ?? (saveError?.field === field ? saveError : undefined);
}

const NO_ISSUES: Issue[] = [];

/** The latest check's warnings and hints, worst first. */
export function checkIssues(check: DraftCheck | null): Issue[] {
  return check?.issues ?? NO_ISSUES;
}

/** The latest check's warnings and hints Rust placed under `field`. */
export function issuesFor(check: DraftCheck | null, field: string): Issue[] {
  return check?.byField?.[field] ?? NO_ISSUES;
}

/** The latest check's warnings and hints about no field of the form, for the head. */
export function unplacedIssues(check: DraftCheck | null): Issue[] {
  return check?.unplaced ?? NO_ISSUES;
}

/** The editor's blocking errors as issues, before its warnings and hints. */
export function editingIssues(errors: FieldError[], warnings: Issue[] = []): Issue[] {
  return [...errors.map((error): Issue => ({ message: error.message, severity: "error", field: error.field })), ...warnings];
}

/** `draft` with the field `key` set to `value`. */
export function withField(draft: Draft, key: string, value: DraftValue): Draft {
  if (draft.kind !== "markdown") return draft;
  return { ...draft, fields: draft.fields.map((field) => (field.key === key ? { ...field, value } : field)) };
}

/** `draft` with its body (a Markdown item) or whole text (any other file) set to `text`. */
export function withText(draft: Draft, text: string): Draft {
  return draft.kind === "markdown" ? { ...draft, body: text } : { ...draft, text };
}

export function fieldValue(draft: Draft, key: string): DraftValue | undefined {
  return draft.kind === "markdown" ? draft.fields.find((field) => field.key === key)?.value : undefined;
}

const initialState = useEditor.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetEditor(patch: Partial<EditorState> = {}) {
  useEditor.setState({ ...initialState, ...patch }, true);
}
