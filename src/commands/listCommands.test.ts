import { registerPageCommands, runPageCommand } from "@burrow/ui";
import { beforeEach, describe, expect, it } from "vitest";
import { resetList, useList } from "../list/state";
import { useSessions } from "../sessions/state";
import { LIST_COMMANDS, LIST_FAMILIES } from "./listCommands";
import { registerFamilies, runMenuCommand } from "./registry";

const state = () => useList.getState();

beforeEach(() => {
  registerPageCommands(LIST_COMMANDS);
  registerFamilies(LIST_FAMILIES);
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

  it("view.sessionPreview also leaves a selected past session for the preview", () => {
    useSessions.setState({ session: "session-notes-1" });

    runPageCommand("view.sessionPreview");

    expect(useSessions.getState().session).toBeNull();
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

  it("go.type.all shows All Items in Types mode and keeps the selected row", () => {
    resetList({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: "skill:a" });

    runPageCommand("go.type.all");

    expect(state()).toMatchObject({ mode: "types", sidebar: { kind: "all" }, selected: "skill:a" });
  });

  it.each([
    ["go.source.plugin:review-kit", "sources", "plugin:review-kit"],
    ["go.location.user", "files", "user"],
  ] as const)("%s opens %s mode at the group %s and keeps the selected row", (id, mode, key) => {
    resetList({ mode: "types", selected: "skill:a" });

    expect(runMenuCommand(id)).toBe(true);

    expect(state()).toMatchObject({ mode, sidebar: { kind: "group", key }, selected: "skill:a" });
  });

  it.each([
    ["go.type.claude-md", "Context Files"],
    ["go.type.memory", "Memory"],
  ])("%s is titled %s", (id, title) => {
    expect(LIST_COMMANDS.find((c) => c.id === id)?.title).toBe(title);
  });

  it("lists the Go commands with All Types first, then the type table's order, Memory second", () => {
    const titles = LIST_COMMANDS.filter((c) => c.id.startsWith("go.type.")).map((c) => c.title);

    expect(titles.slice(0, 4)).toEqual(["All Types", "Context Files", "Memory", "Rules"]);
  });

  it("list.everySessionOnly and list.sortByCost toggle their filters", () => {
    runPageCommand("list.everySessionOnly");
    runPageCommand("list.sortByCost");
    expect(state()).toMatchObject({ everySessionOnly: true, sortByCost: true });

    runPageCommand("list.everySessionOnly");
    expect(state()).toMatchObject({ everySessionOnly: false, sortByCost: true });
  });

  it("titles the Go to Source and Location families", () => {
    expect(LIST_FAMILIES.map((f) => [f.prefix, f.title])).toEqual([
      ["go.source.", "Source"],
      ["go.location.", "Location"],
    ]);
  });

  it("list.search asks the search field for the focus", () => {
    const before = state().searchFocus;

    runPageCommand("list.search");

    expect(state().searchFocus).toBeGreaterThan(before);
  });
});
