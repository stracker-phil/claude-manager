import { beforeEach, describe, expect, it } from "vitest";
import { newItemForm, operationCheck } from "../test/operations";
import { canReview, resetOperations, shownError, useOperations, type OperationSheet } from "./state";

const form = newItemForm();
const sheet = (): OperationSheet => ({ kind: "newItem", form, request: { type: "skill", place: form.place, name: "", description: "", paths: [] } });
const blocked = operationCheck({
  errors: [
    { field: "name", message: "Give it a name" },
    { field: "place", message: "Read-only" },
  ],
});

beforeEach(() => resetOperations());

describe("shownError", () => {
  it("hides a field's error until the field was touched", () => {
    expect(shownError({ check: blocked, touched: {} }, "name")).toBeUndefined();
    expect(shownError({ check: blocked, touched: { name: true } }, "name")).toBe("Give it a name");
  });

  it("shows a place error at once", () => {
    expect(shownError({ check: blocked, touched: {} }, "place")).toBe("Read-only");
  });

  it("shows nothing without a check", () => {
    expect(shownError({ check: null, touched: { name: true } }, "name")).toBeUndefined();
  });
});

describe("canReview", () => {
  const ready = () => ({ sheet: sheet(), check: operationCheck(), busy: false });

  it("allows an open sheet whose check found nothing", () => {
    expect(canReview(ready())).toBe(true);
  });

  it.each([
    ["no sheet is open", { sheet: null }],
    ["there is no check yet", { check: null }],
    ["the check found an error", { check: blocked }],
    ["a plan is being made", { busy: true }],
  ])("refuses when %s", (_, patch) => {
    expect(canReview({ ...ready(), ...patch })).toBe(false);
  });
});

describe("the operations state", () => {
  it("marks the fields of a change as touched and applies it to the request", () => {
    useOperations.getState().open(sheet(), operationCheck());

    useOperations.getState().update({ name: "release-summary" });

    const { sheet: open, touched } = useOperations.getState();
    expect(open?.request).toMatchObject({ name: "release-summary", type: "skill" });
    expect(touched).toEqual({ name: true });
  });

  it("starts with the fields it was opened with as touched", () => {
    useOperations.getState().open(sheet(), operationCheck(), ["name"]);

    expect(shownError({ check: blocked, touched: useOperations.getState().touched }, "name")).toBe("Give it a name");
  });

  it("ignores a change while no sheet is open", () => {
    useOperations.getState().update({ name: "x" });

    expect(useOperations.getState()).toMatchObject({ sheet: null, touched: {} });
  });

  it("forgets everything on close", () => {
    useOperations.getState().open(sheet(), operationCheck(), ["name"]);
    useOperations.getState().setBusy(true);

    useOperations.getState().close();

    expect(useOperations.getState()).toMatchObject({ sheet: null, check: null, touched: {}, review: null, busy: false });
  });
});
