import { beforeEach, describe, expect, it } from "vitest";
import { resetList, useList } from "../list/state";
import { LIST_COMMANDS } from "./listCommands";
import { clearCommands, registerCommands, runPageCommand } from "./registry";

const state = () => useList.getState();

beforeEach(() => {
  clearCommands();
  registerCommands(LIST_COMMANDS);
  resetList();
});

describe("list commands", () => {
  it.each([
    ["view.sources", "sources"],
    ["view.types", "types"],
    ["view.files", "files"],
  ] as const)("%s switches the sidebar to %s mode", (id, mode) => {
    resetList({ mode: mode === "types" ? "files" : "types" });

    expect(runPageCommand(id)).toBe(true);

    expect(state().mode).toBe(mode);
  });

  it("view.environment and view.sessionPreview select those sidebar rows", () => {
    resetList({ sidebar: { kind: "group", key: "user" } });

    runPageCommand("view.sessionPreview");
    expect(state().sidebar).toEqual({ kind: "sessionPreview" });

    runPageCommand("view.environment");
    expect(state().sidebar).toEqual({ kind: "environment" });
  });

  it.each([
    ["go.type.claude-md", "claude-md"],
    ["go.type.skill", "skill"],
    ["go.type.mcp-server", "mcp-server"],
    ["go.type.memory", "memory"],
  ])("%s shows that type in Types mode", (id, type) => {
    runPageCommand(id);

    expect(state().mode).toBe("types");
    expect(state().sidebar).toEqual({ kind: "group", key: type });
  });

  it.each([
    ["go.type.claude-md", "Context Files"],
    ["go.type.memory", "Memory"],
  ])("%s is titled %s", (id, title) => {
    expect(LIST_COMMANDS.find((c) => c.id === id)?.title).toBe(title);
  });

  it("lists the Go commands in the type table's order, Memory second", () => {
    const titles = LIST_COMMANDS.filter((c) => c.id.startsWith("go.type.")).map((c) => c.title);

    expect(titles.slice(0, 3)).toEqual(["Context Files", "Memory", "Rules"]);
  });

  it("list.everySessionOnly and list.sortByCost toggle their filters", () => {
    runPageCommand("list.everySessionOnly");
    runPageCommand("list.sortByCost");
    expect(state()).toMatchObject({ everySessionOnly: true, sortByCost: true });

    runPageCommand("list.everySessionOnly");
    expect(state()).toMatchObject({ everySessionOnly: false, sortByCost: true });
  });

  it("list.search asks the search field for the focus", () => {
    const before = state().searchFocus;

    runPageCommand("list.search");

    expect(state().searchFocus).toBeGreaterThan(before);
  });
});
