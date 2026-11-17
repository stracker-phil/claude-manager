import { beforeEach, describe, expect, it } from "vitest";
import type { Issue } from "../api";
import { hasIssues, resetIssues, useIssues } from "./state";

const issue = (message: string, patch: Partial<Issue> = {}): Issue => ({ message, severity: "warning", field: null, ...patch });

const first = issue("Unknown tool Grepp", { field: "allowed-tools" });
const second = issue("Broken link", { field: "body" });
const third = issue("Vague description", { severity: "hint", field: "description" });

beforeEach(() => {
  resetIssues();
});

describe("useIssues", () => {
  describe("publish", () => {
    it("holds the issues of the row it was given, before the first Next Issue", () => {
      useIssues.getState().publish("skill:a", [first, second]);

      expect(useIssues.getState()).toMatchObject({ row: "skill:a", issues: [first, second], index: -1, request: null });
    });

    it("starts over when another row is shown", () => {
      useIssues.getState().publish("skill:a", [first, second]);
      useIssues.getState().next();

      useIssues.getState().publish("skill:b", [third]);

      expect(useIssues.getState()).toMatchObject({ row: "skill:b", issues: [third], index: -1, request: null });
    });

    it("keeps its place when the same row's issues change", () => {
      useIssues.getState().publish("skill:a", [first, second, third]);
      useIssues.getState().next();
      useIssues.getState().next();

      useIssues.getState().publish("skill:a", [first, second, third, issue("Another")]);

      expect(useIssues.getState().index).toBe(1);
    });

    it("moves its place back inside a shorter list", () => {
      useIssues.getState().publish("skill:a", [first, second, third]);
      useIssues.getState().next();
      useIssues.getState().next();
      useIssues.getState().next();

      useIssues.getState().publish("skill:a", [first]);

      expect(useIssues.getState().index).toBe(0);
    });

    it("clears everything when no item shows", () => {
      useIssues.getState().publish("skill:a", [first]);
      useIssues.getState().next();

      useIssues.getState().publish(null, []);

      expect(useIssues.getState()).toMatchObject({ row: null, issues: [], index: -1, request: null });
    });
  });

  describe("next", () => {
    it("goes through the issues in order and from the last back to the first", () => {
      useIssues.getState().publish("skill:a", [first, second]);
      const seen: Issue[] = [];

      for (let step = 0; step < 3; step++) {
        useIssues.getState().next();
        seen.push(useIssues.getState().request!.issue);
      }

      expect(seen).toEqual([first, second, first]);
    });

    it("counts up so the same issue shown again is a new request", () => {
      useIssues.getState().publish("skill:a", [first]);

      useIssues.getState().next();
      const once = useIssues.getState().request!.count;
      useIssues.getState().next();

      expect(useIssues.getState().request).toEqual({ issue: first, count: once + 1 });
    });

    it("does nothing without issues", () => {
      useIssues.getState().publish("skill:a", []);

      useIssues.getState().next();

      expect(useIssues.getState()).toMatchObject({ index: -1, request: null });
    });
  });
});

describe("hasIssues", () => {
  it("is true for the row whose issues are published", () => {
    useIssues.getState().publish("skill:a", [first]);

    expect(hasIssues("skill:a")).toBe(true);
  });

  it.each([
    ["another row", "skill:b"],
    ["no row", undefined],
  ])("is false for %s", (_name, id) => {
    useIssues.getState().publish("skill:a", [first]);

    expect(hasIssues(id)).toBe(false);
  });

  it("is false for a row published without issues", () => {
    useIssues.getState().publish("skill:a", []);

    expect(hasIssues("skill:a")).toBe(false);
  });
});
