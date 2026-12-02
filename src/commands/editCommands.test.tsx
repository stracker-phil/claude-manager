import { ConfirmHost, getPageCommand, registerPageCommands, runPageCommand, shownToasts, useOverlay } from "@burrow/ui";
import { render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ListRow } from "../api";
import { resetEditor, useEditor } from "../editing/state";
import { resetList } from "../list/state";
import { resetStore } from "../state/store";
import { editForm, skillDraft } from "../test/editing";
import { SKILL_ID, SKILL_PATH, row } from "../test/listView";
import { EDIT_COMMANDS } from "./editCommands";

const mocked = vi.mocked(api, true);

const skill = () => row({ id: SKILL_ID, path: SKILL_PATH, icon: "skill", name: "Release Notes" });
const select = (selected: ListRow | null) => resetList({ selected: selected?.id ?? null, selectedRow: selected });
const enabled = (id: string) => getPageCommand(id)!.when?.() ?? true;

function startEditing(changed = false) {
  const form = editForm();
  resetEditor({ form, draft: changed ? skillDraft({}, "Changed body.") : form.draft, check: form.check });
}

beforeEach(() => {
  vi.clearAllMocks();
  registerPageCommands(EDIT_COMMANDS);
  resetStore();
  resetList();
  resetEditor();
});

describe("edit commands", () => {
  describe("item.edit", () => {
    it("is disabled without a selected row", () => {
      expect(enabled("item.edit")).toBe(false);
      expect(runPageCommand("item.edit")).toBe(false);
    });

    it("is disabled while the selected row is already being edited", () => {
      select(skill());
      startEditing();

      expect(enabled("item.edit")).toBe(false);
    });

    it("opens the editor on the selected row", async () => {
      select(skill());

      expect(runPageCommand("item.edit")).toBe(true);

      await vi.waitFor(() => expect(useEditor.getState().form?.id).toBe(SKILL_ID));
      expect(mocked.itemDraft).toHaveBeenCalledWith(SKILL_ID);
    });

    it("shows why in a toast when Rust refuses the row", async () => {
      mocked.itemDraft.mockRejectedValue({ kind: "read_only", message: "Managed items are read-only", field: null });
      select(skill());

      runPageCommand("item.edit");

      await vi.waitFor(() => expect(useEditor.getState().form).toBeNull());
      expect(shownToasts().map((t) => t.message)).toEqual(["Can't edit this: Managed items are read-only"]);
    });
  });

  describe.each(["item.save", "item.showChanges"])("%s", (id) => {
    it("is disabled while nothing is being edited", () => {
      select(skill());

      expect(enabled(id)).toBe(false);
      expect(runPageCommand(id)).toBe(false);
    });

    it("is disabled while another row is being edited", () => {
      select(row({ id: "agent:reviewer", name: "reviewer" }));
      startEditing();

      expect(enabled(id)).toBe(false);
    });

    it("asks Rust to plan the draft and shows the plan for review", async () => {
      select(skill());
      startEditing(true);

      expect(runPageCommand(id)).toBe(true);

      await vi.waitFor(() => expect(useEditor.getState().review).toMatchObject({ id: "plan-1" }));
      expect(mocked.planItemEdit).toHaveBeenCalledWith(SKILL_ID, skillDraft({}, "Changed body."), "base-1");
    });
  });

  describe.each([
    ["editor.confirmClose", "window:close"],
    ["editor.confirmOpenProject", "project:open"],
    ["editor.confirmSwitch", "environment:continueSwitch"],
  ])("%s", (id, command) => {
    const run = () => {
      render(<ConfirmHost />);
      runPageCommand(id);
    };

    it("goes ahead at once when nothing was changed, telling Rust there is nothing unsaved", async () => {
      select(skill());
      startEditing();

      run();

      await vi.waitFor(() => expect(mocked.runCommand).toHaveBeenCalledWith(command));
      expect(mocked.setUnsavedChanges).toHaveBeenCalledWith(false);
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    });

    it("runs over an open sheet", async () => {
      renderHook(() => useOverlay("sheet"));

      expect(runPageCommand(id)).toBe(true);

      await vi.waitFor(() => expect(mocked.runCommand).toHaveBeenCalledWith(command));
    });

    it("goes ahead without a question when nothing is being edited", async () => {
      run();

      await vi.waitFor(() => expect(mocked.runCommand).toHaveBeenCalledWith(command));
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    });

    it("asks before discarding changes, then goes ahead and leaves the editor on Discard", async () => {
      select(skill());
      startEditing(true);
      run();

      await userEvent.click(await screen.findByRole("button", { name: "Discard" }));

      await vi.waitFor(() => expect(mocked.runCommand).toHaveBeenCalledWith(command));
      expect(mocked.setUnsavedChanges).toHaveBeenCalledWith(false);
      expect(useEditor.getState().form).toBeNull();
    });

    it("stays with the editor and its changes on Cancel", async () => {
      select(skill());
      startEditing(true);
      run();

      await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
      expect(mocked.runCommand).not.toHaveBeenCalled();
      expect(useEditor.getState().form?.id).toBe(SKILL_ID);
    });
  });
});
