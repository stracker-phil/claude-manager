import { describe, expect, it } from "vitest";
import type { DraftCheck, Issue } from "../api";
import { editForm } from "../test/editing";
import { checkIssues, editingIssues, errorFor, isEditing, issuesFor, unplacedIssues } from "./state";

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

describe("checkIssues and issuesFor", () => {
  const unknownTool: Issue = { message: "Unknown tool Grepp", severity: "warning", field: "allowed-tools" };
  const brokenLink: Issue = { message: "Broken link", severity: "warning", field: "body", ranges: [{ from: 4, to: 20 }] };
  const stray: Issue = { message: "Applies to every file", severity: "hint", field: null };
  const checked: DraftCheck = {
    errors: [],
    cost: null,
    issues: [unknownTool, brokenLink, stray],
    byField: { "allowed-tools": [unknownTool], body: [brokenLink] },
    unplaced: [stray],
  };

  it("gives the check's warnings and hints in the order Rust sent them", () => {
    expect(checkIssues(checked)).toEqual([unknownTool, brokenLink, stray]);
  });

  it.each([
    ["no check", null],
    ["a check without issues", { errors: [], cost: null }],
  ])("gives none for %s", (_name, check) => {
    expect(checkIssues(check)).toEqual([]);
  });

  it("gives only the issues Rust grouped under one field", () => {
    expect(issuesFor(checked, "body")).toEqual([brokenLink]);
    expect(issuesFor(checked, "description")).toEqual([]);
    expect(issuesFor(null, "body")).toEqual([]);
    expect(issuesFor({ errors: [], cost: null, issues: [brokenLink] }, "body")).toEqual([]);
  });

  it("gives the issues about no field of the form as unplaced", () => {
    expect(unplacedIssues(checked)).toEqual([stray]);
    expect(unplacedIssues({ errors: [], cost: null })).toEqual([]);
    expect(unplacedIssues(null)).toEqual([]);
  });
});

describe("editingIssues", () => {
  const warning: Issue = { message: "Unknown tool Grepp", severity: "warning", field: "allowed-tools" };
  const hint: Issue = { message: "Vague description", severity: "hint", field: "description" };

  it("lists the blocking errors first, as error issues with their field, then the warnings and hints", () => {
    const issues = editingIssues([{ field: "name", message: "Name is required" }], [warning, hint]);

    expect(issues).toEqual([{ message: "Name is required", severity: "error", field: "name" }, warning, hint]);
  });

  it("is empty without errors and warnings", () => {
    expect(editingIssues([])).toEqual([]);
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
