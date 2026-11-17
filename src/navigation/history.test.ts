import { describe, expect, it } from "vitest";
import { EMPTY_HISTORY, MAX_BACK, SETTLE_MS, stepBack, stepForward, visit, type History, type Place } from "./history";

const place = (patch: Partial<Place> = {}): Place => ({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: null, ...patch });
const rowAt = (selected: string) => place({ selected });

describe("visit", () => {
  it("only sets the current place on the first visit", () => {
    const history = visit(EMPTY_HISTORY, rowAt("a"), 1000);

    expect(history).toMatchObject({ back: [], current: rowAt("a"), forward: [] });
  });

  it("changes nothing when the place is the current one", () => {
    const first = visit(EMPTY_HISTORY, rowAt("a"), 1000);

    expect(visit(first, rowAt("a"), 5000)).toBe(first);
  });

  it("pushes the current place and clears forward when the sidebar group changes", () => {
    const start: History = { back: [], current: rowAt("a"), forward: [rowAt("z")], visitedAt: 1000 };

    const next = visit(start, place({ sidebar: { kind: "group", key: "project" }, selected: "a" }), 1100);

    expect(next.back).toEqual([rowAt("a")]);
    expect(next.forward).toEqual([]);
  });

  it("pushes the current place when the mode changes", () => {
    const start = visit(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visit(start, place({ mode: "types", selected: "a" }), 1100);

    expect(next.back).toEqual([rowAt("a")]);
  });

  it("pushes the current place when the sidebar moves from a group to the environment", () => {
    const start = visit(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visit(start, place({ sidebar: { kind: "environment" } }), 1100);

    expect(next.back).toEqual([rowAt("a")]);
  });

  it("replaces the current place when the row changes quickly in the same group", () => {
    const first = visit(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visit(first, rowAt("b"), 1000 + SETTLE_MS - 1);

    expect(next).toMatchObject({ back: [], current: rowAt("b") });
  });

  it("pushes the current place when the row changes after the settle time", () => {
    const first = visit(EMPTY_HISTORY, rowAt("a"), 1000);

    const next = visit(first, rowAt("b"), 1000 + SETTLE_MS);

    expect(next).toMatchObject({ back: [rowAt("a")], current: rowAt("b") });
  });

  it("measures the settle time from the last replaced place", () => {
    let history = visit(EMPTY_HISTORY, rowAt("a"), 0);
    history = visit(history, rowAt("b"), SETTLE_MS - 1);
    history = visit(history, rowAt("c"), 2 * SETTLE_MS - 2);

    expect(history).toMatchObject({ back: [], current: rowAt("c") });
  });

  it("keeps at most MAX_BACK places behind the current one and drops the oldest", () => {
    let history = visit(EMPTY_HISTORY, rowAt("row-0"), 0);
    for (let i = 1; i <= MAX_BACK + 5; i++) history = visit(history, rowAt(`row-${i}`), i * SETTLE_MS);

    expect(history.back).toHaveLength(MAX_BACK);
    expect(history.back[0]).toEqual(rowAt("row-5"));
    expect(history.back.at(-1)).toEqual(rowAt(`row-${MAX_BACK + 4}`));
  });
});

describe("stepBack and stepForward", () => {
  const middle: History = { back: [rowAt("a"), rowAt("b")], current: rowAt("c"), forward: [rowAt("e"), rowAt("d")], visitedAt: 1000 };

  it("moves back to the nearest place and leaves the current one for forward", () => {
    expect(stepBack(middle)).toMatchObject({ back: [rowAt("a")], current: rowAt("b"), forward: [rowAt("e"), rowAt("d"), rowAt("c")] });
  });

  it("moves forward to the nearest place and leaves the current one for back", () => {
    expect(stepForward(middle)).toMatchObject({ back: [rowAt("a"), rowAt("b"), rowAt("c")], current: rowAt("d"), forward: [rowAt("e")] });
  });

  it("goes back to where it came from after going forward", () => {
    const forward = stepForward(middle)!;

    expect(stepBack(forward)).toMatchObject({ back: middle.back, current: middle.current, forward: middle.forward });
  });

  it("returns null at the ends", () => {
    expect(stepBack({ ...middle, back: [] })).toBeNull();
    expect(stepForward({ ...middle, forward: [] })).toBeNull();
  });

  it("returns null without a current place", () => {
    expect(stepBack(EMPTY_HISTORY)).toBeNull();
    expect(stepForward(EMPTY_HISTORY)).toBeNull();
  });
});
