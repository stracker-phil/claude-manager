import { beforeEach, describe, expect, it } from "vitest";
import { resetList, useList } from "../list/state";
import { goToItem as goToDemoItem } from "../test/goTo";
import { row } from "../test/listView";
import { EMPTY_HISTORY, resetHistory, useHistory, visit, type Place } from "./history";
import { canGoBack, canGoForward, currentPlace, goBack, goForward, goToItem, goToPlace } from "./travel";

const place = (patch: Partial<Place> = {}): Place => ({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: null, ...patch });
const list = () => useList.getState();
const history = () => useHistory.getState();

beforeEach(() => {
  resetList({ restored: true });
  resetHistory();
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

  it.each([{ kind: "environment" }, { kind: "sessionPreview" }] as const)("keeps the %s row selected in the sidebar", ({ kind }) => {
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

  it("selects the environment when the item has no group in the mode", () => {
    const loose = goToDemoItem({ places: { sources: null, types: null, files: null, item: "skill:release-notes", file: null } });

    expect(goToPlace(place(), loose).sidebar).toEqual({ kind: "environment" });
  });
});

describe("goToItem", () => {
  const skill = goToDemoItem();

  it("selects the item in the current mode and its group", () => {
    resetList({ restored: true, mode: "types", sidebar: { kind: "group", key: "rule" } });

    goToItem(skill);

    expect(list()).toMatchObject({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: skill.id, selectedRow: null });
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
    const next = visit(history(), currentPlace(), Date.now());

    expect(next.back).toEqual([place({ selected: "claude-md:user" })]);
  });
});
