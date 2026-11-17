import { describe, expect, it } from "vitest";
import { editForm } from "../test/editing";
import { errorFor, isEditing } from "./state";

describe("errorFor", () => {
  const checked = { errors: [{ field: "name", message: "From the check" }], cost: null };
  const refused = { field: "name", message: "From the save" };

  it("prefers the latest check's error over the one the save was refused with", () => {
    expect(errorFor({ check: checked, saveError: refused }, "name")).toEqual({ field: "name", message: "From the check" });
  });

  it("falls back to the save's error when the check has none for the field", () => {
    expect(errorFor({ check: { errors: [], cost: null }, saveError: refused }, "name")).toEqual(refused);
  });

  it("gives no error for a field neither is about", () => {
    expect(errorFor({ check: checked, saveError: refused }, "description")).toBeUndefined();
    expect(errorFor({ check: null, saveError: null }, "name")).toBeUndefined();
  });
});

describe("isEditing", () => {
  it("is true only for the row the editor is open on", () => {
    const state = { form: editForm({ id: "skill:release-notes" }) };

    expect(isEditing(state, "skill:release-notes")).toBe(true);
    expect(isEditing(state, "agent:reviewer")).toBe(false);
    expect(isEditing(state, undefined)).toBe(false);
    expect(isEditing({ form: null }, "skill:release-notes")).toBe(false);
  });
});
