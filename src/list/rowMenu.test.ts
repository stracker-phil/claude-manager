import { registerPageCommands, setMenuKeys, type MenuEntry, type MenuItem } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ListRow, type Operation } from "../api";
import { ITEM_COMMANDS } from "../commands/itemCommands";
import { resetDetail } from "../detail/state";
import { useRemoval } from "../operations/removal";
import { resetOperations, useOperations } from "../operations/state";
import { planView } from "../test/editing";
import { goToItem } from "../test/goTo";
import { FILE_ID, FOLDER_ID, FOLDER_PATH, IMPORT_ID, SKILL_ID, SKILL_PATH, row } from "../test/listView";
import { newItemForm } from "../test/operations";
import { rowMenu } from "./rowMenu";
import { resetList } from "./state";

const mocked = vi.mocked(api, true);
const items = (entries: MenuEntry[]) => entries.filter((entry): entry is MenuItem => typeof entry === "object" && "text" in entry);
const labels = (entries: MenuEntry[]) => entries.map((entry) => (entry === "separator" ? "-" : "text" in entry ? entry.text : entry.caption));
const entryNamed = (entries: MenuEntry[], text: string) => items(entries).find((entry) => entry.text === text)!;
const shownKeys = (entries: MenuEntry[]) => Object.fromEntries(items(entries).map((entry) => [entry.text, entry.keys]));

const PLUGIN = "review-kit@example-tools";
const OPERATIONS: Operation[] = ["duplicate", "move", "rename"];
const skill = () => row({ id: SKILL_ID, path: SKILL_PATH, icon: "skill", operations: OPERATIONS });
const pluginSkill = () => ({ ...skill(), plugin: PLUGIN });
const command = () => row({ id: "command:deploy", path: "/Users/demo/.claude/commands/deploy.md", icon: "command", operations: [...OPERATIONS, "convert"] });
const folder = () => row({ id: FOLDER_ID, path: FOLDER_PATH, kind: "folder", icon: "folder", newFile: true });
const file = () => row({ id: FILE_ID, path: "/Users/demo/.claude/skills/notes.md", kind: "file", icon: "file", operations: OPERATIONS, newFile: true });
const unlisted = () => row({ id: "mcp:docs", path: "/Users/demo/.claude.json" });
const importRow = () => row({ id: IMPORT_ID, path: "/Users/demo/.claude/docs/style.md", kind: "import", icon: "import" });

const READING = ["Show Source", "-", "Reveal in Finder", "Copy Path"];
const TRANSFERS = ["Duplicate", "Move…", "Rename…", "Convert to Skill"];

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(navigator.clipboard.writeText).mockResolvedValue(undefined);
  resetList();
  resetDetail();
  resetOperations();
  useRemoval.setState({ review: null, busy: false });
});

describe("rowMenu", () => {
  describe("order and slots", () => {
    it.each<[string, () => ListRow, string[]]>([
      ["an item", skill, [...READING, "-", ...TRANSFERS, "Remove…"]],
      ["a plugin item", pluginSkill, [...READING, "-", ...TRANSFERS, "Uninstall Plugin…"]],
      ["a file row", file, [...READING, "-", ...TRANSFERS, "Remove…", "New File…"]],
      ["a folder row", folder, ["Reveal in Finder", "Copy Path", "-", "New File…"]],
      ["a folder row that takes no new file", () => ({ ...folder(), newFile: false }), ["Reveal in Finder", "Copy Path"]],
      ["an import row", importRow, READING],
      ["a row without operations", unlisted, READING],
      ["a row without operations that takes a new file", () => ({ ...unlisted(), newFile: true }), [...READING, "-", "New File…"]],
    ])("lists the entries of %s", (_, clicked, expected) => {
      expect(labels(rowMenu(clicked()))).toEqual(expected);
    });

    it("puts Go to Winning Item below Show Source on a shadowed row", () => {
      const winner = goToItem({ id: "rule:style-project", places: { sources: "project", types: "rule", files: "project", item: "rule:style-project", file: null } });

      expect(labels(rowMenu({ ...unlisted(), winner })).slice(0, 3)).toEqual(["Show Source", "Go to Winning Item", "-"]);
    });
  });

  describe("disabled entries", () => {
    it("lists an operation Rust doesn't offer and turns it off", () => {
      expect(entryNamed(rowMenu(skill()), "Convert to Skill").disabled).toBe(true);
      expect(entryNamed(rowMenu(skill()), "Duplicate").disabled).toBe(false);
      expect(entryNamed(rowMenu(command()), "Convert to Skill").disabled).toBe(false);
    });

    it("turns Remove… on only for a row Rust marks removable, as a danger entry", () => {
      expect(entryNamed(rowMenu({ ...skill(), removable: true }), "Remove…")).toMatchObject({ disabled: false, danger: true });
      expect(entryNamed(rowMenu(skill()), "Remove…").disabled).toBe(true);
    });

    it("offers Uninstall Plugin… as a danger entry, even when the row isn't removable", () => {
      expect(entryNamed(rowMenu(pluginSkill()), "Uninstall Plugin…")).toMatchObject({ disabled: false, danger: true });
    });

    it.each<[string, () => void]>([
      ["an operation sheet", () => useOperations.getState().open({ kind: "newFile", form: { row: FOLDER_ID, folder: "", displayFolder: "", check: newItemForm().check }, request: { row: FOLDER_ID, name: "" } }, newItemForm().check)],
      ["a removal review", () => useRemoval.setState({ review: planView() })],
    ])("turns the operations off and keeps the reading actions on while %s is open", (_, open) => {
      open();

      const entries = items(rowMenu({ ...file(), removable: true }));

      expect(entries.filter((entry) => entry.disabled).map((entry) => entry.text)).toEqual(["Duplicate", "Move…", "Rename…", "Convert to Skill", "Remove…", "New File…"]);
    });
  });

  describe("choosing an entry while another row is selected", () => {
    beforeEach(() => {
      const other = row({ id: "agent:reviewer", path: "/Users/demo/.claude/agents/reviewer.md", operations: [...OPERATIONS, "convert"], removable: true, plugin: "other-kit@example-tools", newFile: true });
      resetList({ selected: other.id, selectedRow: other });
    });

    it.each([
      ["Duplicate", "duplicate"],
      ["Move…", "move"],
      ["Rename…", "rename"],
      ["Convert to Skill", "convert"],
    ])("%s asks Rust for the %s sheet of the clicked row", (text, operation) => {
      entryNamed(rowMenu(command()), text).run!();

      expect(mocked.transferForm).toHaveBeenCalledWith(operation, "command:deploy");
    });

    it("Remove… asks Rust for the removal plan of the clicked row", () => {
      entryNamed(rowMenu({ ...skill(), removable: true }), "Remove…").run!();

      expect(mocked.planRemoval).toHaveBeenCalledWith(SKILL_ID);
    });

    it("Uninstall Plugin… asks Rust for the removal plan of the clicked row's plugin", () => {
      entryNamed(rowMenu(pluginSkill()), "Uninstall Plugin…").run!();

      expect(mocked.planPluginRemoval).toHaveBeenCalledWith(PLUGIN);
    });

    it("New File… asks Rust for the sheet of the clicked folder", () => {
      entryNamed(rowMenu(folder()), "New File…").run!();

      expect(mocked.newFileForm).toHaveBeenCalledWith(FOLDER_ID);
    });

    it("Reveal in Finder asks Rust to show the clicked row", () => {
      entryNamed(rowMenu(skill()), "Reveal in Finder").run!();

      expect(mocked.revealInFinder).toHaveBeenCalledWith(SKILL_ID);
    });

    it("Copy Path writes the clicked row's path to the clipboard", () => {
      entryNamed(rowMenu(skill()), "Copy Path").run!();

      expect(navigator.clipboard.writeText).toHaveBeenCalledWith(SKILL_PATH);
    });
  });

  describe("keys", () => {
    beforeEach(() => {
      registerPageCommands(ITEM_COMMANDS);
      setMenuKeys({ "page:item.duplicate": "Mod+D", "page:item.revealInFinder": "Mod+Shift+R", "page:file.new": "Mod+Alt+N" });
    });

    it("shows the owner's key on the entries of an item or file row", () => {
      expect(shownKeys(rowMenu(file()))).toMatchObject({ Duplicate: "Mod+D", "Reveal in Finder": "Mod+Shift+R", "New File…": "Mod+Alt+N", "Move…": undefined });
    });

    it("shows no key on a folder row's entries", () => {
      expect(shownKeys(rowMenu(folder()))).toEqual({ "Reveal in Finder": undefined, "Copy Path": undefined, "New File…": undefined });
    });
  });
});
