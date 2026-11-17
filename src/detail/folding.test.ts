import { describe, expect, it } from "vitest";
import { heading, outlinedBody, paragraph } from "../test/itemDetail";
import { headingsAbove, hiddenBlocks } from "./folding";

const { body } = outlinedBody();

describe("hiddenBlocks", () => {
  it("hides nothing without folded headings", () => {
    expect(hiddenBlocks(body, undefined)).toEqual([false, false, false, false, false, false]);
    expect(hiddenBlocks(body, {})).toEqual([false, false, false, false, false, false]);
  });

  it("hides what follows a folded heading up to the next heading of its level, nested headings included", () => {
    expect(hiddenBlocks(body, { overview: true })).toEqual([false, true, true, true, false, false]);
  });

  it("hides only up to the next heading of a higher level for a folded sub-heading", () => {
    expect(hiddenBlocks(body, { details: true })).toEqual([false, false, false, true, false, false]);
  });

  it("keeps the heading itself visible", () => {
    expect(hiddenBlocks(body, { usage: true })[4]).toBe(false);
  });

  it("hides everything after a folded heading when no later heading ends it", () => {
    expect(hiddenBlocks(body, { usage: true })).toEqual([false, false, false, false, false, true]);
  });

  it("ends a fold at a heading of a lower level than the folded one", () => {
    const blocks = [heading(2, "a", "A"), paragraph("under a"), heading(1, "b", "B"), paragraph("under b")];

    expect(hiddenBlocks(blocks, { a: true })).toEqual([false, true, false, false]);
  });
});

describe("headingsAbove", () => {
  it("lists the headings a heading sits under, outermost first", () => {
    expect(headingsAbove(body, "details")).toEqual(["overview"]);
  });

  it("is empty for a top-level heading", () => {
    expect(headingsAbove(body, "usage")).toEqual([]);
  });

  it("is empty for an unknown heading", () => {
    expect(headingsAbove(body, "missing")).toEqual([]);
  });
});
