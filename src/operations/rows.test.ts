import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Operation } from "../api";
import type { MenuEntry, MenuItem } from "../components/menu";
import { resetList } from "../list/state";
import { FILE_ID, FOLDER_ID, FOLDER_PATH, IMPORT_ID, SKILL_ID, row } from "../test/listView";
import { operationEntries } from "./rows";

const mocked = vi.mocked(api, true);
const items = (entries: MenuEntry[]) => entries.filter((entry): entry is MenuItem => typeof entry === "object" && "text" in entry);
const labels = (entries: MenuEntry[]) => entries.map((entry) => (entry === "separator" ? "-" : "text" in entry ? entry.text : entry.caption));
const entryNamed = (entries: MenuEntry[], text: string) => items(entries).find((entry) => entry.text === text)!;

const OPERATIONS: Operation[] = ["duplicate", "move", "rename"];
const skill = () => row({ id: SKILL_ID, path: "/Users/demo/.claude/skills/release-notes/SKILL.md", icon: "skill", operations: OPERATIONS });
const command = () => row({ id: "command:deploy", path: "/Users/demo/.claude/commands/deploy.md", icon: "command", operations: [...OPERATIONS, "convert"] });
const folder = () => row({ id: FOLDER_ID, path: FOLDER_PATH, kind: "folder", icon: "folder", newFile: true });
const file = () => row({ id: FILE_ID, path: "/Users/demo/.claude/skills/notes.md", kind: "file", icon: "file", operations: OPERATIONS, newFile: true });
const unlisted = () => row({ id: "mcp:docs", path: "/Users/demo/.claude.json" });
const importRow = () => row({ id: IMPORT_ID, path: "/Users/demo/.claude/docs/style.md", kind: "import", icon: "import" });

beforeEach(() => {
  vi.clearAllMocks();
  resetList();
});

describe("operationEntries", () => {
  it("gives an item the file operations", () => {
    expect(labels(operationEntries(skill()))).toEqual(["-", "Duplicate", "Move…", "Rename…", "Convert to Skill", "Remove…"]);
  });

  it("gives a file the same operations, with New File where Rust offers it", () => {
    expect(labels(operationEntries(file()))).toEqual(["-", "Duplicate", "Move…", "Rename…", "Convert to Skill", "Remove…", "New File…"]);
  });

  it("turns Remove on only for a row Rust marks removable, as a danger entry", () => {
    const removable = entryNamed(operationEntries({ ...skill(), removable: true }), "Remove…");

    expect(removable).toMatchObject({ enabled: true, danger: true });
    expect(entryNamed(operationEntries(skill()), "Remove…").enabled).toBe(false);
  });

  it("Remove asks Rust for the removal plan of the row", () => {
    entryNamed(operationEntries({ ...skill(), removable: true }), "Remove…").run!();

    expect(mocked.planRemoval).toHaveBeenCalledWith(SKILL_ID);
  });

  describe("a row from a plugin", () => {
    const pluginSkill = () => ({ ...skill(), plugin: "review-kit@example-tools" });

    it("gets Uninstall Plugin… in place of Remove…", () => {
      expect(labels(operationEntries(pluginSkill()))).toEqual(["-", "Duplicate", "Move…", "Rename…", "Convert to Skill", "Uninstall Plugin…"]);
    });

    it("offers Uninstall Plugin… as a danger entry, even when the row isn't removable", () => {
      expect(entryNamed(operationEntries(pluginSkill()), "Uninstall Plugin…")).toMatchObject({ danger: true });
    });

    it("Uninstall Plugin… asks Rust for the removal plan of the row's plugin", () => {
      entryNamed(operationEntries(pluginSkill()), "Uninstall Plugin…").run!();

      expect(mocked.planPluginRemoval).toHaveBeenCalledWith("review-kit@example-tools");
      expect(mocked.planRemoval).not.toHaveBeenCalled();
    });
  });

  it("gives a folder New File only where Rust offers it", () => {
    expect(operationEntries({ ...folder(), newFile: false })).toEqual([]);

    expect(labels(operationEntries(folder()))).toEqual(["-", "New File…"]);
  });

  it("gives an import row nothing", () => {
    resetList({ mode: "files" });

    expect(operationEntries(importRow())).toEqual([]);
  });

  it("gives a row Rust lists no operations for nothing, or only New File where Rust offers it", () => {
    expect(operationEntries(unlisted())).toEqual([]);

    expect(labels(operationEntries({ ...unlisted(), newFile: true }))).toEqual(["-", "New File…"]);
  });

  it("turns Convert to Skill on only when Rust lists it", () => {
    expect(entryNamed(operationEntries(command()), "Convert to Skill").enabled).toBe(true);
    expect(entryNamed(operationEntries(skill()), "Convert to Skill").enabled).toBe(false);
  });

  it.each([
    ["Duplicate", "duplicate"],
    ["Move…", "move"],
    ["Rename…", "rename"],
    ["Convert to Skill", "convert"],
  ])("%s asks Rust for the %s sheet of the row", (text, operation) => {
    entryNamed(operationEntries(command()), text).run!();

    expect(mocked.transferForm).toHaveBeenCalledWith(operation, "command:deploy");
  });

  it("New File asks Rust for the sheet of the folder row", () => {
    resetList({ mode: "files" });

    entryNamed(operationEntries(folder()), "New File…").run!();

    expect(mocked.newFileForm).toHaveBeenCalledWith(FOLDER_ID);
  });
});
