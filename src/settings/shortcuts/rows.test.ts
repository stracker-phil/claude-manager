import { describe, expect, it } from "vitest";
import type { MenuShortcut } from "../../api";
import { holdersOf, shortcutRows } from "./rows";

const item = (command: string, label: string, key: string | null): MenuShortcut => ({ menu: "File", label, command, key, defaultKey: key });

const MENU = [item("app:print", "Print", "Mod+P"), item("edit:undo", "Undo", "Mod+Z"), item("edit:redo", "Redo", "Mod+Z")];

const rows = shortcutRows(MENU, {});
const row = (title: string) => rows.find((r) => r.title === title)!;
const holders = (title: string, key: string) => holdersOf(rows, row(title), key).map((r) => r.title);

describe("holdersOf", () => {
  it("lists every other menu command that has the key", () => {
    expect(holders("Print", "Mod+Z")).toEqual(["Undo", "Redo"]);
  });

  it("leaves the row itself out", () => {
    expect(holders("Undo", "Mod+Z")).toEqual(["Redo"]);
  });

  it("is empty for a key nobody has", () => {
    expect(holders("Print", "Mod+J")).toEqual([]);
  });

  it("compares keys by their stored spelling", () => {
    expect(holders("Print", "Cmd+Z")).toEqual(["Undo", "Redo"]);
  });

  it("finds a menu command for a page key, since menu keys work in every window", () => {
    expect(holders("Close Settings", "Mod+P")).toEqual(["Print"]);
  });

  it("finds a page command of the same window", () => {
    expect(holders("Close Settings", "Mod+F")).toEqual(["Search Settings"]);
  });

  it("ignores a page command of the other window", () => {
    expect(holders("Command Palette", "Mod+F")).toEqual([]);
  });
});
