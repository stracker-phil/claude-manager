import { ConfirmHost, shownToasts } from "@burrow/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createElement } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetEditor } from "../editing/state";
import { resetList, useList } from "../list/state";
import { resetStore } from "../state/store";
import { editForm, planView, skillDraft, text } from "../test/editing";
import { goToItem } from "../test/goTo";
import { FILE_ID, FOLDER_ID, SKILL_ID, row } from "../test/listView";
import { PROJECT_PLACE, USER_PLACE, landing, newItemForm, operationCheck } from "../test/operations";
import { applyOperation, backToSheet, openNewFile, openNewItem, openTransfer, reviewSheet, selectLanding, showLanding } from "./actions";
import { resetOperations, useOperations } from "./state";

const mocked = vi.mocked(api, true);
const toasts = () => shownToasts().map((t) => [t.kind, t.message]);
const rustError = (message: string) => ({ kind: "invalid", message, field: null });
const sheet = () => useOperations.getState().sheet;

beforeEach(async () => {
  Object.assign(api, (await import("../test/apiMock")).createApiMock());
  resetStore();
  resetList();
  resetEditor();
  resetOperations();
});

describe("openNewItem", () => {
  it("opens the sheet on Rust's form with an empty request", async () => {
    await openNewItem();

    expect(sheet()).toMatchObject({ kind: "newItem", request: { type: "skill", place: USER_PLACE, name: "", description: "", paths: [] } });
    expect(useOperations.getState().check).toEqual(newItemForm().check);
  });

  it("sends the selected row and the sidebar group as the hint", async () => {
    const selected = row({ id: SKILL_ID });
    resetList({ selected: SKILL_ID, selectedRow: selected, sidebar: { kind: "group", key: "skill" } });

    await openNewItem();

    expect(mocked.newItemForm).toHaveBeenCalledWith({ row: SKILL_ID, group: "skill" });
  });

  it("sends no hint when nothing is selected and no group is open", async () => {
    await openNewItem();

    expect(mocked.newItemForm).toHaveBeenCalledWith({ row: null, group: null });
  });

  it("says why when Rust can't make the form", async () => {
    mocked.newItemForm.mockRejectedValue(rustError("No profile"));

    await openNewItem();

    expect(sheet()).toBeNull();
    expect(toasts()).toEqual([["error", "Can't make a new item: No profile"]]);
  });
});

describe("openNewFile", () => {
  it("opens the sheet for the folder of the given row", async () => {
    await openNewFile(FOLDER_ID);

    expect(mocked.newFileForm).toHaveBeenCalledWith(FOLDER_ID);
    expect(sheet()).toMatchObject({ kind: "newFile", request: { row: FOLDER_ID, name: "" } });
  });

  it("starts from the selected row when none is given", async () => {
    resetList({ selected: FILE_ID, selectedRow: row({ id: FILE_ID, kind: "file" }) });

    await openNewFile();

    expect(mocked.newFileForm).toHaveBeenCalledWith(FILE_ID);
  });

  it("does nothing without a row", async () => {
    await openNewFile();

    expect(mocked.newFileForm).not.toHaveBeenCalled();
    expect(sheet()).toBeNull();
  });

  it("says why when Rust refuses the folder", async () => {
    mocked.newFileForm.mockRejectedValue(rustError("Plugin files are read-only"));

    await openNewFile(FOLDER_ID);

    expect(toasts()).toEqual([["error", "Can't make a file there: Plugin files are read-only"]]);
  });
});

describe("openTransfer", () => {
  it("opens the sheet with the name and place Rust proposes and the name touched", async () => {
    await openTransfer("duplicate", SKILL_ID);

    expect(mocked.transferForm).toHaveBeenCalledWith("duplicate", SKILL_ID);
    expect(sheet()).toMatchObject({ kind: "transfer", request: { operation: "duplicate", id: SKILL_ID, place: USER_PLACE, name: "release-notes-copy" } });
    expect(useOperations.getState().touched).toEqual({ name: true });
  });

  it("acts on the selected row when no id is given", async () => {
    resetList({ selected: SKILL_ID, selectedRow: row({ id: SKILL_ID }) });

    await openTransfer("rename");

    expect(mocked.transferForm).toHaveBeenCalledWith("rename", SKILL_ID);
  });

  it("does nothing without a row", async () => {
    await openTransfer("move");

    expect(mocked.transferForm).not.toHaveBeenCalled();
  });

  it.each([
    ["duplicate", "Can't duplicate this"],
    ["move", "Can't move this"],
    ["rename", "Can't rename this"],
    ["convert", "Can't convert this"],
  ] as const)("says why a refused %s can't be done", async (operation, prefix) => {
    mocked.transferForm.mockRejectedValue(rustError("Managed settings are read-only"));

    await openTransfer(operation, SKILL_ID);

    expect(sheet()).toBeNull();
    expect(toasts()).toEqual([["error", `${prefix}: Managed settings are read-only`]]);
  });
});

describe("reviewSheet", () => {
  const open = async () => {
    await openTransfer("move", SKILL_ID);
    useOperations.getState().setCheck(operationCheck(), sheet()!.request);
  };

  it("asks Rust to plan the request and shows the plan", async () => {
    mocked.planTransfer.mockResolvedValue(planView({ id: "plan-9", summary: "Move Release Notes" }));
    await open();

    await reviewSheet();

    expect(mocked.planTransfer).toHaveBeenCalledWith({ operation: "move", id: SKILL_ID, place: PROJECT_PLACE, name: "release-notes" });
    expect(useOperations.getState()).toMatchObject({ review: { id: "plan-9" }, busy: false });
  });

  it("checks again first when the check is older than the request, and stops on an error", async () => {
    await open();
    useOperations.getState().update({ place: USER_PLACE });
    mocked.checkTransfer.mockResolvedValue(operationCheck({ errors: [{ field: "place", message: "It is already there" }] }));

    await reviewSheet();

    expect(mocked.planTransfer).not.toHaveBeenCalled();
    expect(useOperations.getState()).toMatchObject({ review: null, busy: false, check: { errors: [{ field: "place" }] } });
  });

  it("shows Rust's reason when planning fails and frees the sheet", async () => {
    mocked.planTransfer.mockRejectedValue(rustError("The target exists"));
    await open();

    await reviewSheet();

    expect(toasts()).toEqual([["error", "The target exists"]]);
    expect(useOperations.getState()).toMatchObject({ review: null, busy: false });
  });

  it("does nothing while a plan is being made", async () => {
    await open();
    useOperations.getState().setBusy(true);

    await reviewSheet();

    expect(mocked.planTransfer).not.toHaveBeenCalled();
  });
});

describe("backToSheet", () => {
  it("drops the plan and tells Rust, keeping the sheet as it was filled in", async () => {
    await openNewFile(FOLDER_ID);
    useOperations.getState().update({ name: "notes.md" });
    useOperations.getState().showReview(planView({ id: "plan-4" }));

    backToSheet();

    expect(useOperations.getState().review).toBeNull();
    expect(mocked.discardPlan).toHaveBeenCalledWith("plan-4");
    expect(sheet()?.request).toMatchObject({ name: "notes.md" });
  });
});

describe("applyOperation", () => {
  const reviewing = async (summary = "Duplicate Release Notes", changed = true) => {
    await openTransfer("duplicate", SKILL_ID);
    useOperations.getState().showReview(planView({ id: "plan-2", summary, changed }));
  };

  it("applies the plan, closes the sheet and selects the item it made when it landed in the open environment", async () => {
    await reviewing();

    await applyOperation();

    expect(mocked.applyOperation).toHaveBeenCalledWith("plan-2");
    expect(mocked.landingRow).toHaveBeenCalledWith("/Users/demo/.claude/skills/release-notes-copy/SKILL.md");
    expect(sheet()).toBeNull();
    expect(toasts()).toEqual([["success", "Duplicate Release Notes"]]);
    expect(useList.getState().selected).toBe("skill:release-notes-copy");
  });

  it("offers Show with Rust's message when it landed in another environment", async () => {
    mocked.applyOperation.mockResolvedValue(landing({ inCurrent: false, message: "Move Release Notes in Project · northwind-notes" }));
    await reviewing("Move Release Notes");

    await applyOperation();

    const [toast] = shownToasts();
    expect(toast).toMatchObject({ kind: "success", message: "Move Release Notes in Project · northwind-notes", action: { label: "Show" } });
    expect(mocked.landingRow).not.toHaveBeenCalled();
  });

  it("opens the other environment and selects the result when Show is chosen", async () => {
    const elsewhere = landing({ inCurrent: false, profile: "/Users/demo/.claude-work", project: null, label: "User · Work" });
    mocked.applyOperation.mockResolvedValue(elsewhere);
    await reviewing();
    await applyOperation();

    shownToasts()[0].action!.run();

    await vi.waitFor(() => expect(mocked.landingRow).toHaveBeenCalledWith(elsewhere.path));
    expect(mocked.selectEnvironment).toHaveBeenCalledWith("/Users/demo/.claude-work", null);
  });

  it("closes the sheet and shows Rust's reason when applying fails", async () => {
    mocked.applyOperation.mockRejectedValue({ kind: "conflict", message: "The file changed", field: null });
    await reviewing();

    await applyOperation();

    expect(sheet()).toBeNull();
    expect(toasts()).toEqual([["error", "The file changed"]]);
  });

  it("applies nothing for a plan that changes nothing", async () => {
    await reviewing("Nothing", false);

    await applyOperation();

    expect(mocked.applyOperation).not.toHaveBeenCalled();
  });

  it("applies nothing without a plan", async () => {
    await openTransfer("duplicate", SKILL_ID);

    await applyOperation();

    expect(mocked.applyOperation).not.toHaveBeenCalled();
  });
});

describe("selectLanding", () => {
  it("selects the item the file holds", async () => {
    const item = goToItem({ id: "agent:reviewer", places: { sources: "user", types: "agent", files: "user", item: "agent:reviewer", file: null } });
    mocked.landingRow.mockResolvedValue({ kind: "item", item });

    await selectLanding("/Users/demo/.claude/agents/reviewer.md");

    expect(useList.getState()).toMatchObject({ selected: "agent:reviewer", search: "" });
  });

  it("shows the file row where Rust says, clearing the search", async () => {
    mocked.landingRow.mockResolvedValue({ kind: "file", mode: "files", sidebar: { kind: "environment" }, selected: FILE_ID });
    resetList({ mode: "sources", search: "notes", sidebar: { kind: "group", key: "user" } });

    await selectLanding("/Users/demo/.claude/skills/notes.md");

    expect(useList.getState()).toMatchObject({ mode: "files", sidebar: { kind: "environment" }, selected: FILE_ID, search: "" });
  });

  it("says so when the row can't be found", async () => {
    mocked.landingRow.mockRejectedValue({ kind: "not_found", message: "Not listed", field: null });

    await selectLanding("/Users/demo/.claude/x.md");

    expect(toasts()).toEqual([["error", "Can't show it: Not listed"]]);
  });
});

describe("showLanding", () => {
  const elsewhere = () => landing({ inCurrent: false, profile: "/Users/demo/.claude-work", project: null, label: "User · Work" });

  it("keeps the environment when the owner keeps their unsaved edits", async () => {
    const form = editForm();
    resetEditor({ form, draft: skillDraft({ name: text("Changed") }), check: form.check });

    render(createElement(ConfirmHost));
    const shown = showLanding(elsewhere());
    await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    await shown;

    expect(mocked.selectEnvironment).not.toHaveBeenCalled();
    expect(mocked.landingRow).not.toHaveBeenCalled();
  });

  it("opens the environment after the owner discards their edits", async () => {
    const form = editForm();
    resetEditor({ form, draft: skillDraft({ name: text("Changed") }), check: form.check });

    render(createElement(ConfirmHost));
    const shown = showLanding(elsewhere());
    await userEvent.click(await screen.findByRole("button", { name: "Discard" }));
    await shown;

    expect(mocked.selectEnvironment).toHaveBeenCalledWith("/Users/demo/.claude-work", null);
    expect(mocked.landingRow).toHaveBeenCalled();
  });

  it("names the place when it can't be opened", async () => {
    mocked.selectEnvironment.mockRejectedValue({ kind: "not_found", message: "Folder is gone", field: null });

    await showLanding(elsewhere());

    expect(toasts()).toEqual([["error", "Can't open User · Work: Folder is gone"]]);
    expect(mocked.landingRow).not.toHaveBeenCalled();
  });
});
