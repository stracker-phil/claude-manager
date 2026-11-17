import { create } from "zustand";
import type { NewFileForm, NewFileRequest, NewItemForm, NewItemRequest, OperationCheck, PlanView, TransferForm, TransferRequest } from "../api";

/** The open operation sheet: what Rust started it from and what the owner has filled in so far. */
export type OperationSheet =
  | { kind: "newItem"; form: NewItemForm; request: NewItemRequest }
  | { kind: "newFile"; form: NewFileForm; request: NewFileRequest }
  | { kind: "transfer"; form: TransferForm; request: TransferRequest };

/** New Item, New File, Duplicate, Move, Rename and Convert to Skill; UI only. Rust builds the forms, checks what
 *  was typed and plans the operation. */
export interface OperationsState {
  sheet: OperationSheet | null;
  /** Rust's latest check of the sheet's request: the target, what blocks it, what to know. */
  check: OperationCheck | null;
  /** The request `check` is for. */
  checked: OperationSheet["request"] | null;
  /** Fields the owner changed (or that came filled in), whose errors show. */
  touched: Record<string, true>;
  /** The plan the review shows; the sheet waits behind it. */
  review: PlanView | null;
  /** A plan is being made or applied. */
  busy: boolean;

  open: (sheet: OperationSheet, check: OperationCheck, touched?: string[]) => void;
  /** Changes the request's `field`s and marks them touched. */
  update: (patch: Partial<NewItemRequest> | Partial<NewFileRequest> | Partial<TransferRequest>) => void;
  setCheck: (check: OperationCheck, request: OperationSheet["request"]) => void;
  showReview: (plan: PlanView | null) => void;
  setBusy: (busy: boolean) => void;
  close: () => void;
}

export const useOperations = create<OperationsState>()((set) => ({
  sheet: null,
  check: null,
  checked: null,
  touched: {},
  review: null,
  busy: false,

  open: (sheet, check, touched = []) => set({ sheet, check, checked: sheet.request, touched: Object.fromEntries(touched.map((field) => [field, true])), review: null, busy: false }),
  update: (patch) =>
    set((s) => {
      if (!s.sheet) return {};
      const touched = { ...s.touched, ...Object.fromEntries(Object.keys(patch).map((field) => [field, true as const])) };
      return { sheet: { ...s.sheet, request: { ...s.sheet.request, ...patch } } as OperationSheet, touched };
    }),
  setCheck: (check, checked) => set({ check, checked }),
  showReview: (review) => set({ review }),
  setBusy: (busy) => set({ busy }),
  close: () => set({ sheet: null, check: null, checked: null, touched: {}, review: null, busy: false }),
}));

/** The check's error for `field` once the owner has touched it; a place error shows at once. */
export function shownError(state: Pick<OperationsState, "check" | "touched">, field: string): string | undefined {
  if (field !== "place" && !state.touched[field]) return undefined;
  return state.check?.errors.find((error) => error.field === field)?.message;
}

/** Rust's latest check found nothing that blocks the operation (`reviewSheet` checks again when it is older than
 *  what the sheet holds). */
export function canReview(state: Pick<OperationsState, "check" | "busy" | "sheet">): boolean {
  return !!state.sheet && !!state.check && state.check.errors.length === 0 && !state.busy;
}

const initialState = useOperations.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetOperations(patch: Partial<OperationsState> = {}) {
  useOperations.setState({ ...initialState, ...patch }, true);
}
