import { beforeEach, describe, expect, it } from "vitest";
import type { UiState } from "../api";
import { DEFAULT_UI } from "../test/apiMock";
import { row } from "../test/listView";
import { listsItems, resetList, savedPart, useList } from "./state";

const state = () => useList.getState();
const skill = row({
  id: "skill:a",
  places: { sources: "user", types: "skill", files: "user", item: "skill:a", file: "file:/demo/a/SKILL.md" },
});

beforeEach(() => resetList());

describe("the initial list state", () => {
  it("selects All Items in the sidebar", () => {
    expect(state().sidebar).toEqual({ kind: "all" });
  });
});

describe("listsItems", () => {
  it.each([
    [{ kind: "all" }, true],
    [{ kind: "group", key: "user" }, true],
    [{ kind: "environment" }, false],
    [{ kind: "sessionPreview" }, false],
  ] as const)("is decided for %j", (selection, expected) => {
    expect(listsItems(selection)).toBe(expected);
  });
});

describe("selectSidebar", () => {
  it("keeps the selected row when All Items is chosen", () => {
    resetList({ sidebar: { kind: "group", key: "user" }, selected: "skill:a", selectedRow: skill });

    state().selectSidebar({ kind: "all" });

    expect(state().sidebar).toEqual({ kind: "all" });
    expect(state().selected).toBe("skill:a");
    expect(state().selectedRow).toBe(skill);
  });

  it.each([{ kind: "environment" }, { kind: "sessionPreview" }] as const)("clears the selected row when %j is chosen", (selection) => {
    resetList({ selected: "skill:a", selectedRow: skill });

    state().selectSidebar(selection);

    expect(state().sidebar).toEqual(selection);
    expect(state().selected).toBeNull();
    expect(state().selectedRow).toBeNull();
  });

  it("keeps the selected row when a group is chosen", () => {
    resetList({ selected: "skill:a", selectedRow: skill });

    state().selectSidebar({ kind: "group", key: "user" });

    expect(state().sidebar).toEqual({ kind: "group", key: "user" });
    expect(state().selected).toBe("skill:a");
  });
});

describe("setMode", () => {
  it("follows the selected row into the new mode and its group", () => {
    resetList({ sidebar: { kind: "group", key: "user" }, selected: "skill:a", selectedRow: skill });

    state().setMode("files");

    expect(state().mode).toBe("files");
    expect(state().selected).toBe("file:/demo/a/SKILL.md");
    expect(state().sidebar).toEqual({ kind: "group", key: "user" });
  });

  it("returns to the group a mode showed last when switching back without a selected row", () => {
    resetList({ sidebar: { kind: "group", key: "user" } });
    state().setMode("types");
    state().selectSidebar({ kind: "group", key: "agent" });

    state().setMode("sources");

    expect(state().sidebar).toEqual({ kind: "group", key: "user" });
    state().setMode("types");
    expect(state().sidebar).toEqual({ kind: "group", key: "agent" });
  });

  it("changes nothing when the mode is already current", () => {
    resetList({ sidebar: { kind: "group", key: "user" } });

    state().setMode("sources");

    expect(state().sidebar).toEqual({ kind: "group", key: "user" });
  });
});

describe("jumpToType", () => {
  it("shows the type in Types mode", () => {
    state().jumpToType("skill");

    expect(state().mode).toBe("types");
    expect(state().sidebar).toEqual({ kind: "group", key: "skill" });
  });

  it("remembers the group the previous mode showed", () => {
    resetList({ sidebar: { kind: "group", key: "project" } });

    state().jumpToType("skill");
    state().setMode("sources");

    expect(state().sidebar).toEqual({ kind: "group", key: "project" });
  });
});

describe("jumpTo", () => {
  it("shows a group of a mode and keeps the selected row", () => {
    resetList({ selected: "skill:a", selectedRow: skill });

    state().jumpTo("files", { kind: "group", key: "user" });

    expect(state().mode).toBe("files");
    expect(state().sidebar).toEqual({ kind: "group", key: "user" });
    expect(state().selected).toBe("skill:a");
    expect(state().selectedRow).toBe(skill);
  });

  it("shows All Items of a mode", () => {
    resetList({ mode: "sources", sidebar: { kind: "group", key: "user" } });

    state().jumpTo("types", { kind: "all" });

    expect(state().mode).toBe("types");
    expect(state().sidebar).toEqual({ kind: "all" });
  });

  it("remembers the group the previous mode showed", () => {
    resetList({ mode: "sources", sidebar: { kind: "group", key: "project" } });

    state().jumpTo("types", { kind: "group", key: "skill" });
    state().setMode("sources");

    expect(state().sidebar).toEqual({ kind: "group", key: "project" });
    expect(state().selected).toBeNull();
  });
});

describe("showGroup", () => {
  it("shows the group in its mode with no row selected", () => {
    resetList({ selected: "skill:a", selectedRow: skill });

    state().showGroup("types", "skill");

    expect(state().mode).toBe("types");
    expect(state().sidebar).toEqual({ kind: "group", key: "skill" });
    expect(state().selected).toBeNull();
    expect(state().selectedRow).toBeNull();
  });

  it("remembers the group the previous mode showed", () => {
    resetList({ sidebar: { kind: "group", key: "project" } });

    state().showGroup("types", "skill");
    state().setMode("sources");

    expect(state().sidebar).toEqual({ kind: "group", key: "project" });
  });
});

describe("toggleFolded", () => {
  it("folds a folder and unfolds it on the second call", () => {
    state().toggleFolded("folder:/demo");
    expect(state().folded).toEqual({ "folder:/demo": true });

    state().toggleFolded("folder:/demo");
    expect(state().folded).toEqual({});
  });
});

describe("restore", () => {
  it("takes the saved mode, selection, row and filters and marks the list as restored", () => {
    const ui: UiState = {
      sidebarHidden: true,
      sidebarMode: "types",
      sidebarSelection: { kind: "group", key: "skill" },
      selected: "skill:a",
      everySessionOnly: true,
      sortByCost: true,
    };

    state().restore(ui);

    expect(state()).toMatchObject({
      restored: true,
      mode: "types",
      sidebar: { kind: "group", key: "skill" },
      selected: "skill:a",
      everySessionOnly: true,
      sortByCost: true,
    });
  });
});

describe("savedPart", () => {
  it("is what restore takes, with the sidebar's visibility", () => {
    resetList({ mode: "files", sidebar: { kind: "sessionPreview" }, selected: "file:/demo", sortByCost: true, search: "style" });

    expect(savedPart(state(), true)).toEqual({
      ...DEFAULT_UI,
      sidebarHidden: true,
      sidebarMode: "files",
      sidebarSelection: { kind: "sessionPreview" },
      selected: "file:/demo",
      sortByCost: true,
    });
  });
});
