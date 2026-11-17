import { describe, expect, it } from "vitest";
import type { SidebarMode, SidebarSelection } from "../api";
import { listView, row, section } from "../test/listView";
import { findRow, listQuery, modeSwitch, rowStartingWith, selectableRows, shownSections, unfoldedRows } from "./rows";

const folder = (id: string, depth: number) => row({ id, kind: "folder", name: id, depth });
const file = (id: string, depth: number) => row({ id, kind: "file", name: id, depth });
const ids = (rows: { id: string }[]) => rows.map((r) => r.id);

describe("findRow", () => {
  const view = listView({
    sections: [section({ rows: [row({ id: "a", name: "Alpha" })] }), section({ key: "other", rows: [row({ id: "b", name: "Beta" })] })],
  });

  it("finds a row in any section", () => {
    expect(findRow(view, "b")?.name).toBe("Beta");
  });

  it.each([["missing"], [null]])("finds nothing for %s", (id) => {
    expect(findRow(view, id)).toBeUndefined();
  });

  it("finds nothing before the list has arrived", () => {
    expect(findRow(undefined, "a")).toBeUndefined();
  });
});

describe("unfoldedRows", () => {
  const rows = [folder("A", 0), file("a1", 1), folder("B", 1), file("b1", 2), file("a2", 1), folder("C", 0), file("c1", 1)];

  it("shows every row while nothing is folded", () => {
    expect(ids(unfoldedRows(rows, {}))).toEqual(["A", "a1", "B", "b1", "a2", "C", "c1"]);
  });

  it("hides everything below a folded folder and shows the next row at its depth again", () => {
    expect(ids(unfoldedRows(rows, { A: true }))).toEqual(["A", "C", "c1"]);
  });

  it("hides only the rows below a folded inner folder", () => {
    expect(ids(unfoldedRows(rows, { B: true }))).toEqual(["A", "a1", "B", "a2", "C", "c1"]);
  });
});

describe("selectableRows", () => {
  it("skips folders and the rows a folded folder hides", () => {
    const shown = shownSections([section({ key: "x", rows: [folder("A", 0), file("a1", 1), file("top", 0)] })], {});
    expect(ids(selectableRows(shown))).toEqual(["a1", "top"]);

    const folded = shownSections([section({ key: "x", rows: [folder("A", 0), file("a1", 1), file("top", 0)] })], { A: true });
    expect(ids(selectableRows(folded))).toEqual(["top"]);
  });
});

describe("modeSwitch", () => {
  const places = { sources: "user", types: "skill", files: "user", item: "skill:a", file: "file:/demo/a/SKILL.md" };
  const selectedRow = row({ id: "skill:a", places });
  const base = { sidebar: { kind: "environment" } as SidebarSelection, selected: "skill:a", selectedRow, sidebarByMode: {} };

  it.each<[SidebarMode, string]>([
    ["files", "file:/demo/a/SKILL.md"],
    ["types", "skill:a"],
    ["sources", "skill:a"],
  ])("selects the row that stands for the selected item in %s mode", (mode, expected) => {
    expect(modeSwitch(base, mode).selected).toBe(expected);
  });

  it("keeps the selected row when it has no counterpart in the new mode", () => {
    const state = { ...base, selectedRow: row({ id: "skill:a", places: { ...places, file: null } }) };

    expect(modeSwitch(state, "files").selected).toBe("skill:a");
  });

  it("ignores the places of a row that is no longer the selected one", () => {
    const state = { ...base, selected: "skill:b" };

    expect(modeSwitch(state, "files").selected).toBe("skill:b");
  });

  it("moves a selected group to the group that holds the selected item in the new mode", () => {
    const state = { ...base, sidebar: { kind: "group", key: "user" } as SidebarSelection };

    expect(modeSwitch(state, "types").sidebar).toEqual({ kind: "group", key: "skill" });
  });

  it("falls back to All Items when the selected item has no group in the new mode", () => {
    const state = {
      ...base,
      sidebar: { kind: "group", key: "user" } as SidebarSelection,
      selectedRow: row({ id: "skill:a", places: { ...places, files: null } }),
      sidebarByMode: { files: { kind: "group", key: "project" } as SidebarSelection },
    };

    expect(modeSwitch(state, "files").sidebar).toEqual({ kind: "all" });
  });

  it("returns to the group the mode showed last when no row is selected", () => {
    const state = {
      sidebar: { kind: "group", key: "user" } as SidebarSelection,
      selected: null,
      selectedRow: null,
      sidebarByMode: { types: { kind: "group", key: "agent" } as SidebarSelection },
    };

    expect(modeSwitch(state, "types").sidebar).toEqual({ kind: "group", key: "agent" });
  });

  it("falls back to All Items when no row is selected and the mode showed nothing before", () => {
    const state = { sidebar: { kind: "group", key: "user" } as SidebarSelection, selected: null, selectedRow: null, sidebarByMode: {} };

    expect(modeSwitch(state, "files").sidebar).toEqual({ kind: "all" });
  });

  it.each<SidebarSelection>([{ kind: "all" }, { kind: "environment" }, { kind: "sessionPreview" }])("leaves the %j selection where it is", (sidebar) => {
    expect(modeSwitch({ ...base, sidebar }, "files").sidebar).toEqual(sidebar);
  });
});

describe("listQuery", () => {
  const state = { mode: "types" as const, sidebar: { kind: "environment" } as SidebarSelection, search: "  style ", everySessionOnly: true, sortByCost: false };

  it("trims the search and asks for everything while the environment is selected", () => {
    expect(listQuery(state)).toEqual({ mode: "types", group: null, search: "style", everySessionOnly: true, sortByCost: false });
  });

  it("asks for everything while All Items is selected", () => {
    expect(listQuery({ ...state, sidebar: { kind: "all" } }).group).toBeNull();
  });

  it("asks for the selected group", () => {
    expect(listQuery({ ...state, sidebar: { kind: "group", key: "skill" } }).group).toBe("skill");
  });

  it("asks for everything while the session preview is selected", () => {
    expect(listQuery({ ...state, sidebar: { kind: "sessionPreview" } }).group).toBeNull();
  });
});

describe("rowStartingWith", () => {
  const rows = [row({ id: "1", name: "Agents" }), row({ id: "2", name: "rules" }), row({ id: "3", name: "Release Notes" })];

  it("finds the first row from the start index whose name starts with the prefix, ignoring case", () => {
    expect(rowStartingWith(rows, "RU", 0)?.id).toBe("2");
  });

  it("wraps around past the end", () => {
    expect(rowStartingWith(rows, "a", 1)?.id).toBe("1");
  });

  it("starts the search at the given row", () => {
    expect(rowStartingWith(rows, "r", 2)?.id).toBe("3");
  });

  it("finds nothing when no name starts with the prefix", () => {
    expect(rowStartingWith(rows, "z", 0)).toBeNull();
  });
});
