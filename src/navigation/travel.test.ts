import { emptyHistory } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetEditor, useEditor } from "../editing/state";
import { resetList, useList } from "../list/state";
import { DEFAULT_UI } from "../test/apiMock";
import { goToItem as goToDemoItem } from "../test/goTo";
import { row } from "../test/listView";
import {
  canGoBack,
  canGoForward,
  currentPlace,
  goBack,
  goForward,
  goToItem,
  goToPlace,
  MAX_BACK,
  resetHistory,
  selectFromLaunch,
  SETTLE_MS,
  useHistory,
  visitPlace,
  type History,
  type Place,
} from "./travel";

const mocked = vi.mocked(api, true);

const place = (patch: Partial<Place> = {}): Place => ({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: null, ...patch });
const list = () => useList.getState();
const history = () => useHistory.getState();
const EMPTY_HISTORY = emptyHistory<Place>();

beforeEach(() => {
  vi.clearAllMocks();
  resetList({ restored: true });
  resetHistory();
  resetEditor();
});

describe("goBack and goForward", () => {
  const before = place({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: "skill:release-notes" });
  const now = place({ selected: "claude-md:user" });

  it("restores the mode, sidebar and selected row of the place before", () => {
    resetList({ restored: true, ...now });
    useHistory.setState({ back: [before], current: now, forward: [], visitedAt: 0 }, true);

    goBack();

    expect(list()).toMatchObject({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: "skill:release-notes" });
  });

  it("restores the place left by going back on forward", () => {
    resetList({ restored: true, ...before });
    useHistory.setState({ back: [], current: before, forward: [now], visitedAt: 0 }, true);

    goForward();

    expect(list()).toMatchObject({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: "claude-md:user" });
  });

  it("moves between places without adding to the history", () => {
    resetList({ restored: true, ...now });
    useHistory.setState({ back: [before], current: now, forward: [], visitedAt: 0 }, true);

    goBack();
    expect(history()).toMatchObject({ back: [], current: before, forward: [now] });

    goForward();
    expect(history()).toMatchObject({ back: [before], current: now, forward: [] });
  });

  it("keeps the selected row's data while the place still selects it", () => {
    const shown = row({ id: "claude-md:user" });
    resetList({ restored: true, ...before, selected: "claude-md:user", selectedRow: shown });
    useHistory.setState({ back: [], current: before, forward: [now], visitedAt: 0 }, true);

    goForward();

    expect(list().selectedRow).toBe(shown);
  });

  it("drops the selected row's data when the place selects another row", () => {
    resetList({ restored: true, ...now, selectedRow: row({ id: "claude-md:user" }) });
    useHistory.setState({ back: [before], current: now, forward: [], visitedAt: 0 }, true);

    goBack();

    expect(list().selectedRow).toBeNull();
  });

  it("does nothing at the ends of the history", () => {
    resetList({ restored: true, ...now });
    useHistory.setState({ ...EMPTY_HISTORY, current: now }, true);

    goBack();
    goForward();

    expect(list()).toMatchObject(now);
    expect(history().current).toEqual(now);
  });
});

describe("canGoBack and canGoForward", () => {
  it("follow whether the history has places behind and ahead", () => {
    expect([canGoBack(EMPTY_HISTORY), canGoForward(EMPTY_HISTORY)]).toEqual([false, false]);
    expect([canGoBack({ ...EMPTY_HISTORY, back: [place()] }), canGoForward({ ...EMPTY_HISTORY, forward: [place()] })]).toEqual([true, true]);
  });
});

describe("goToPlace", () => {
  const skill = goToDemoItem();

  it("selects the item's row under its group when a group is selected", () => {
    const next = goToPlace(place({ sidebar: { kind: "group", key: "project" } }), skill);

    expect(next).toEqual({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: skill.id });
  });

  it.each([{ kind: "all" }, { kind: "environment" }, { kind: "sessionPreview" }] as const)("keeps the %s row selected in the sidebar", ({ kind }) => {
    const next = goToPlace(place({ sidebar: { kind } }), skill);

    expect(next.sidebar).toEqual({ kind });
    expect(next.selected).toBe(skill.id);
  });

  it("keeps Types mode and selects the item's type group", () => {
    const next = goToPlace(place({ mode: "types", sidebar: { kind: "group", key: "rule" } }), skill);

    expect(next).toEqual({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: skill.id });
  });

  it("keeps Files mode and selects the item's file under its folder group", () => {
    const next = goToPlace(place({ mode: "files" }), skill);

    expect(next).toEqual({ mode: "files", sidebar: { kind: "group", key: "user" }, selected: skill.places.file });
  });

  it("falls back to Sources when Files mode has no row for the item", () => {
    const connector = goToDemoItem({ id: "mcp-server:docs", places: { sources: "connectors", types: "mcp-server", files: null, item: "mcp-server:docs", file: null } });

    const next = goToPlace(place({ mode: "files", sidebar: { kind: "group", key: "user" } }), connector);

    expect(next).toEqual({ mode: "sources", sidebar: { kind: "group", key: "connectors" }, selected: "mcp-server:docs" });
  });

  it("selects All Items when the item has no group in the mode", () => {
    const loose = goToDemoItem({ places: { sources: null, types: null, files: null, item: "skill:release-notes", file: null } });

    expect(goToPlace(place(), loose).sidebar).toEqual({ kind: "all" });
  });
});

describe("goToItem", () => {
  const skill = goToDemoItem();

  it("selects the item in the current mode and its group", () => {
    resetList({ restored: true, mode: "types", sidebar: { kind: "group", key: "rule" } });

    goToItem(skill);

    expect(list()).toMatchObject({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: skill.id, selectedRow: null });
  });

  it("switches to the given mode and selects the item's file in its folder group", () => {
    resetList({ restored: true, mode: "sources", sidebar: { kind: "group", key: "project" } });

    goToItem(skill, "files");

    expect(list()).toMatchObject({ mode: "files", sidebar: { kind: "group", key: "user" }, selected: skill.places.file, selectedRow: null });
  });

  it("remembers the sidebar selection of the mode it leaves when it switches mode", () => {
    resetList({ restored: true, mode: "sources", sidebar: { kind: "group", key: "project" } });

    goToItem(skill, "files");

    expect(list().sidebarByMode.sources).toEqual({ kind: "group", key: "project" });
  });

  it("falls back to Sources when the given Files mode has no file for the item", () => {
    const connector = goToDemoItem({ id: "mcp-server:docs", places: { sources: "connectors", types: "mcp-server", files: null, item: "mcp-server:docs", file: null } });
    resetList({ restored: true, mode: "types", sidebar: { kind: "group", key: "skill" } });

    goToItem(connector, "files");

    expect(list()).toMatchObject({ mode: "sources", sidebar: { kind: "group", key: "connectors" }, selected: "mcp-server:docs" });
  });

  it("keeps the current mode when the given mode is null", () => {
    resetList({ restored: true, mode: "types", sidebar: { kind: "group", key: "rule" } });

    goToItem(skill, null);

    expect(list()).toMatchObject({ mode: "types", selected: skill.id });
  });

  it("clears the search", () => {
    resetList({ restored: true, search: "style" });

    goToItem(skill);

    expect(list().search).toBe("");
  });

  it("turns Every Session Only off for an item that does not load every session", () => {
    resetList({ restored: true, everySessionOnly: true });

    goToItem(goToDemoItem({ everySession: false }));

    expect(list().everySessionOnly).toBe(false);
  });

  it("keeps Every Session Only on for an item that loads every session", () => {
    resetList({ restored: true, everySessionOnly: true });

    goToItem(goToDemoItem({ everySession: true }));

    expect(list().everySessionOnly).toBe(true);
  });

  it("remembers the sidebar selection the mode had before", () => {
    resetList({ restored: true, sidebar: { kind: "group", key: "project" } });

    goToItem(skill);

    expect(list().sidebarByMode.sources).toEqual({ kind: "group", key: "project" });
  });

  it("makes the move a step of its own in the history, even right after another selection", () => {
    resetList({ restored: true, selected: "claude-md:user" });
    useHistory.setState({ ...EMPTY_HISTORY, current: place({ selected: "claude-md:user" }), visitedAt: Date.now() }, true);

    goToItem(skill);
    const next = visitPlace(history(), currentPlace(), Date.now());

    expect(next.back).toEqual([place({ selected: "claude-md:user" })]);
  });
});

describe("selectFromLaunch", () => {
  const skill = goToDemoItem();

  it("selects the item in the current mode when no mode is given", async () => {
    resetList({ restored: true, mode: "types", sidebar: { kind: "group", key: "rule" } });

    selectFromLaunch(skill, null, false);

    expect(list()).toMatchObject({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: skill.id });
  });

  it("selects the item's file in the given mode", () => {
    selectFromLaunch(skill, "files", false);

    expect(list()).toMatchObject({ mode: "files", selected: skill.places.file });
  });

  it("opens the editor on the selected item when edit is true", async () => {
    selectFromLaunch(skill, null, true);

    await vi.waitFor(() => expect(useEditor.getState().form?.id).toBe(skill.id));
    expect(mocked.itemDraft).toHaveBeenCalledWith(skill.id);
  });

  it("edits the file row when the mode selects the file", async () => {
    selectFromLaunch(skill, "files", true);

    await vi.waitFor(() => expect(useEditor.getState().form?.id).toBe(skill.places.file));
  });

  it("waits for the saved window state, then wins over the selection it restores", async () => {
    resetList({ restored: false });

    selectFromLaunch(skill, null, true);

    expect(list().selected).toBeNull();
    expect(mocked.itemDraft).not.toHaveBeenCalled();

    list().restore({ ...DEFAULT_UI, selected: "claude-md:user" });

    expect(list().selected).toBe(skill.id);
    await vi.waitFor(() => expect(useEditor.getState().form?.id).toBe(skill.id));
  });

  it("leaves the editor closed when edit is false", async () => {
    selectFromLaunch(skill, null, false);

    await Promise.resolve();
    expect(mocked.itemDraft).not.toHaveBeenCalled();
    expect(useEditor.getState().form).toBeNull();
  });
});

const rowAt = (selected: string) => place({ selected });

describe("visitPlace", () => {
  it("only sets the current place on the first visit", () => {
    const history = visitPlace(EMPTY_HISTORY, rowAt("a"), 1000);

    expect(history).toMatchObject({ back: [], current: rowAt("a"), forward: [] });
  });

  it("changes nothing when the place is the current one", () => {
    const first = visitPlace(EMPTY_HISTORY, rowAt("a"), 1000);

    expect(visitPlace(first, rowAt("a"), 5000)).toBe(first);
  });

  it("pushes the current place and clears forward when the sidebar group changes", () => {
    const start: History = { back: [], current: rowAt("a"), forward: [rowAt("z")], visitedAt: 1000 };

    const next = visitPlace(start, place({ sidebar: { kind: "group", key: "project" }, selected: "a" }), 1100);

    expect(next.back).toEqual([rowAt("a")]);
    expect(next.forward).toEqual([]);
  });

  it("pushes the current place when the mode changes", () => {
    const start = visitPlace(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visitPlace(start, place({ mode: "types", selected: "a" }), 1100);

    expect(next.back).toEqual([rowAt("a")]);
  });

  it("pushes the current place when the sidebar moves from a group to the environment", () => {
    const start = visitPlace(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visitPlace(start, place({ sidebar: { kind: "environment" } }), 1100);

    expect(next.back).toEqual([rowAt("a")]);
  });

  it("replaces the current place when the row changes quickly in the same group", () => {
    const first = visitPlace(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visitPlace(first, rowAt("b"), 1000 + SETTLE_MS - 1);

    expect(next).toMatchObject({ back: [], current: rowAt("b") });
  });

  it("pushes the current place when the row changes after the settle time", () => {
    const first = visitPlace(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visitPlace(first, rowAt("b"), 1000 + SETTLE_MS);

    expect(next).toMatchObject({ back: [rowAt("a")], current: rowAt("b") });
  });

  it("measures the settle time from the last replaced place", () => {
    let history = visitPlace(EMPTY_HISTORY, rowAt("a"), 0);
    history = visitPlace(history, rowAt("b"), SETTLE_MS - 1);
    history = visitPlace(history, rowAt("c"), 2 * SETTLE_MS - 2);

    expect(history).toMatchObject({ back: [], current: rowAt("c") });
  });

  it("keeps at most MAX_BACK places behind the current one and drops the oldest", () => {
    let history = visitPlace(EMPTY_HISTORY, rowAt("row-0"), 0);
    for (let i = 1; i <= MAX_BACK + 5; i++) history = visitPlace(history, rowAt(`row-${i}`), i * SETTLE_MS);

    expect(history.back).toHaveLength(MAX_BACK);
    expect(history.back[0]).toEqual(rowAt("row-5"));
    expect(history.back.at(-1)).toEqual(rowAt(`row-${MAX_BACK + 4}`));
  });
});
