import { ConfirmHost, shownToasts } from "@burrow/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createElement } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetEditor, useEditor } from "../editing/state";
import { resetList, useList } from "../list/state";
import { resetStore } from "../state/store";
import { editForm, skillDraft } from "../test/editing";
import { DEMO_PROJECT } from "../test/environment";
import { goToItem } from "../test/goTo";
import { itemCommands, projectCommands } from "./goTo";

const mocked = vi.mocked(api, true);
const byLabel = <T extends { label: string }>(list: T[], label: string) => list.find((c) => c.label === label)!;

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  resetList({ restored: true });
  resetEditor();
});

describe("itemCommands", () => {
  it("shows an item's slug beside its name and its type and source at the right", () => {
    const [command] = itemCommands([goToItem()]);

    expect(command).toMatchObject({ label: "Release Notes", note: "release-notes", meta: "Skill · User", glyph: "skill", section: "Items" });
  });

  it("puts a recently opened item in its own section", () => {
    const [command] = itemCommands([goToItem({ recent: true })]);

    expect(command.section).toBe("Recently Opened");
  });

  it("shows no slug when the item has none", () => {
    const [command] = itemCommands([goToItem({ slug: "" })]);

    expect(command.note).toBeUndefined();
  });

  it("finds an item by its slug as well as its name", () => {
    const [command] = itemCommands([goToItem()]);

    expect(command.detail).toContain("release-notes");
  });

  it("selects the item in the list when chosen, under its group when a group was selected", () => {
    resetList({ restored: true, sidebar: { kind: "group", key: "project" } });
    const [command] = itemCommands([goToItem()]);

    command.run();

    expect(useList.getState()).toMatchObject({ selected: "skill:release-notes", sidebar: { kind: "group", key: "user" } });
  });
});

describe("projectCommands", () => {
  const all = (open: string | null) => {
    const { projects, projectActions } = projectCommands([DEMO_PROJECT], open, "Mod+Shift+O");
    return [...projects, ...projectActions];
  };
  const commands = all(DEMO_PROJECT.path);

  it("lists the recent projects with their folder, then No Project and Open Project", () => {
    expect(commands.map((c) => c.label)).toEqual(["northwind-notes", "No Project", "Open Project"]);
    expect(commands[0]).toMatchObject({ note: "~/work/northwind-notes", section: "Recent Projects" });
  });

  it("checks the open project, and No Project only when none is open", () => {
    expect(commands.map((c) => c.checked)).toEqual([true, false, undefined]);
    expect(all(null).map((c) => c.checked)).toEqual([false, true, undefined]);
  });

  it("opens the project that is chosen", async () => {
    byLabel(commands, "northwind-notes").run();

    await vi.waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(DEMO_PROJECT.path));
  });

  it("closes the project when No Project is chosen", async () => {
    byLabel(commands, "No Project").run();

    await vi.waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(null));
  });

  describe("while an edit has unsaved changes", () => {
    const form = editForm();
    const startDirtyEdit = () => resetEditor({ form, draft: skillDraft({}, "Changed body.") });

    it("asks first and opens the project once the changes are discarded", async () => {
      startDirtyEdit();
      render(createElement(ConfirmHost));

      byLabel(commands, "northwind-notes").run();
      expect(await screen.findByRole("alertdialog", { name: "Discard your changes?" })).toBeInTheDocument();
      expect(mocked.selectProject).not.toHaveBeenCalled();
      await userEvent.click(screen.getByRole("button", { name: "Discard" }));

      await vi.waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(DEMO_PROJECT.path));
      expect(useEditor.getState().form).toBeNull();
    });

    it("stays on the project and keeps the editor when the owner cancels", async () => {
      startDirtyEdit();
      render(createElement(ConfirmHost));

      byLabel(commands, "No Project").run();
      await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));

      await vi.waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
      expect(mocked.selectProject).not.toHaveBeenCalled();
      expect(useEditor.getState().form).not.toBeNull();
    });
  });

  it("runs Open Project on the Rust bus and shows its key", () => {
    const open = byLabel(commands, "Open Project");

    open.run();

    expect(mocked.runCommand).toHaveBeenCalledWith("project:open");
    expect(open.binding).toBe("Mod+Shift+O");
  });

  it("shows an error toast when the project cannot be opened", async () => {
    mocked.selectProject.mockRejectedValue({ kind: "io", message: "No such folder", code: null });

    byLabel(commands, "northwind-notes").run();

    await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: expect.stringContaining("Could not open the project") }]));
  });
});
