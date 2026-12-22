import { getPageCommand, registerPageCommands, runPageCommand } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ListRow, type Operation } from "../api";
import { resetList } from "../list/state";
import { useRemoval } from "../operations/removal";
import { resetOperations, useOperations } from "../operations/state";
import { resetStore } from "../state/store";
import { planView } from "../test/editing";
import { FILE_ID, FOLDER_ID, SKILL_ID, row } from "../test/listView";
import { newItemForm } from "../test/operations";
import { ITEM_COMMANDS } from "./itemCommands";

const mocked = vi.mocked(api, true);
const enabled = (id: string) => getPageCommand(id)!.when!();
const select = (selected: ListRow | null, mode: "sources" | "files" = "sources") => resetList({ mode, selected: selected?.id ?? null, selectedRow: selected });

const OPERATIONS: Operation[] = ["duplicate", "move", "rename"];
const skill = () => row({ id: SKILL_ID, path: "/Users/demo/.claude/skills/release-notes/SKILL.md", icon: "skill", operations: OPERATIONS });
const command = () => row({ id: "command:deploy", path: "/Users/demo/.claude/commands/deploy.md", icon: "command", operations: [...OPERATIONS, "convert"] });
const file = () => row({ id: FILE_ID, path: "/Users/demo/.claude/skills/notes.md", kind: "file", icon: "file", operations: OPERATIONS, newFile: true });
const folder = () => row({ id: FOLDER_ID, path: "/Users/demo/.claude/skills", kind: "folder", icon: "folder", newFile: true });
const connector = () => row({ id: "import:x", kind: "import", path: null });

const ITEM_OPERATIONS = ["item.duplicate", "item.move", "item.rename"];

beforeEach(() => {
  vi.clearAllMocks();
  registerPageCommands(ITEM_COMMANDS);
  resetStore();
  resetList();
  resetOperations();
  useRemoval.setState({ review: null, busy: false });
});

describe("row commands", () => {
  describe("item.new", () => {
    it("is available without a selection and runs the New Item form", () => {
      expect(enabled("item.new")).toBe(true);

      runPageCommand("item.new");

      expect(mocked.newItemForm).toHaveBeenCalled();
    });

    it("is off while a sheet is open", () => {
      useOperations.getState().open({ kind: "newItem", form: newItemForm(), request: { type: "skill", place: newItemForm().place, name: "", description: "", paths: [] } }, newItemForm().check);

      expect(enabled("item.new")).toBe(false);
      expect(runPageCommand("item.new")).toBe(false);
    });
  });

  describe("the item operations", () => {
    it.each(ITEM_OPERATIONS)("%s is off without a selected row", (id) => {
      expect(enabled(id)).toBe(false);
    });

    it.each(ITEM_OPERATIONS)("%s is on for a selected row Rust offers it on and off for one without operations", (id) => {
      select(skill());
      expect(enabled(id)).toBe(true);

      select(file(), "files");
      expect(enabled(id)).toBe(true);

      select(connector());
      expect(enabled(id)).toBe(false);
    });

    it.each([
      ["item.duplicate", "duplicate"],
      ["item.move", "move"],
      ["item.rename", "rename"],
    ])("%s asks Rust for the %s sheet of the selected row", (id, operation) => {
      select(skill());

      runPageCommand(id);

      expect(mocked.transferForm).toHaveBeenCalledWith(operation, SKILL_ID);
    });

    it("are off while a sheet is open", () => {
      select(skill());
      useOperations.getState().open({ kind: "newFile", form: { row: FOLDER_ID, folder: "", displayFolder: "", check: newItemForm().check }, request: { row: FOLDER_ID, name: "" } }, newItemForm().check);

      expect(ITEM_OPERATIONS.some(enabled)).toBe(false);
    });
  });

  describe("item.convertToSkill", () => {
    it("is on only for a row whose operations include convert", () => {
      select(command());
      expect(enabled("item.convertToSkill")).toBe(true);

      select(skill());
      expect(enabled("item.convertToSkill")).toBe(false);
    });

    it("asks Rust for the convert sheet", () => {
      select(command());

      runPageCommand("item.convertToSkill");

      expect(mocked.transferForm).toHaveBeenCalledWith("convert", "command:deploy");
    });
  });

  describe("item.remove", () => {
    const removableSkill = () => ({ ...skill(), removable: true });

    it("is off without a selected row", () => {
      expect(enabled("item.remove")).toBe(false);
    });

    it("is on for a row Rust marks removable and off for one it doesn't", () => {
      select(removableSkill());
      expect(enabled("item.remove")).toBe(true);

      select({ ...skill(), removable: false });
      expect(enabled("item.remove")).toBe(false);

      select(skill());
      expect(enabled("item.remove")).toBe(false);
    });

    it("asks Rust for the removal plan of the selected row", () => {
      select(removableSkill());

      runPageCommand("item.remove");

      expect(mocked.planRemoval).toHaveBeenCalledWith(SKILL_ID);
    });

    it("is off while a removal review is open", () => {
      select(removableSkill());
      useRemoval.setState({ review: planView() });

      expect(enabled("item.remove")).toBe(false);
      expect(runPageCommand("item.remove")).toBe(false);
    });

    it("is off while a sheet is open", () => {
      select(removableSkill());
      useOperations.getState().open({ kind: "newFile", form: { row: FOLDER_ID, folder: "", displayFolder: "", check: newItemForm().check }, request: { row: FOLDER_ID, name: "" } }, newItemForm().check);

      expect(enabled("item.remove")).toBe(false);
    });

    it("turns the other operations off while a removal review is open", () => {
      select(skill());
      useRemoval.setState({ review: planView() });

      expect(ITEM_OPERATIONS.some(enabled)).toBe(false);
    });
  });

  describe("plugin.uninstall", () => {
    const pluginSkill = () => ({ ...skill(), plugin: "review-kit@example-tools" });

    it("is off without a selected row", () => {
      expect(enabled("plugin.uninstall")).toBe(false);
    });

    it("is on for a row that comes from a plugin and off for one that doesn't", () => {
      select(pluginSkill());
      expect(enabled("plugin.uninstall")).toBe(true);

      select(skill());
      expect(enabled("plugin.uninstall")).toBe(false);
    });

    it("asks Rust for the removal plan of the selected row's plugin", () => {
      select(pluginSkill());

      runPageCommand("plugin.uninstall");

      expect(mocked.planPluginRemoval).toHaveBeenCalledWith("review-kit@example-tools");
    });

    it("is off while a removal review is open", () => {
      select(pluginSkill());
      useRemoval.setState({ review: planView() });

      expect(enabled("plugin.uninstall")).toBe(false);
      expect(runPageCommand("plugin.uninstall")).toBe(false);
    });

    it("is off while a sheet is open", () => {
      select(pluginSkill());
      useOperations.getState().open({ kind: "newFile", form: { row: FOLDER_ID, folder: "", displayFolder: "", check: newItemForm().check }, request: { row: FOLDER_ID, name: "" } }, newItemForm().check);

      expect(enabled("plugin.uninstall")).toBe(false);
    });
  });

  describe("file.new", () => {
    it("is off for a row Rust doesn't offer it on", () => {
      select({ ...file(), newFile: false }, "files");

      expect(enabled("file.new")).toBe(false);
    });

    it("is off without a row with a path and for an import row", () => {
      expect(enabled("file.new")).toBe(false);

      select(connector(), "files");
      expect(enabled("file.new")).toBe(false);
    });

    it("is on for a file in Files mode and asks Rust for the sheet of its row", () => {
      select(file(), "files");
      expect(enabled("file.new")).toBe(true);

      runPageCommand("file.new");

      expect(mocked.newFileForm).toHaveBeenCalledWith(FILE_ID);
    });

    it("is on for a selected folder row in Files mode", () => {
      select(folder(), "files");

      expect(enabled("file.new")).toBe(true);
    });

    it("is off while a removal review is open", () => {
      select(file(), "files");
      useRemoval.setState({ review: planView() });

      expect(enabled("file.new")).toBe(false);
      expect(runPageCommand("file.new")).toBe(false);
    });

    it("is off while a sheet is open", () => {
      select(file(), "files");
      useOperations.getState().open({ kind: "newFile", form: { row: FOLDER_ID, folder: "", displayFolder: "", check: newItemForm().check }, request: { row: FOLDER_ID, name: "" } }, newItemForm().check);

      expect(enabled("file.new")).toBe(false);
    });
  });
});
