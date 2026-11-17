import { beforeEach, describe, expect, it } from "vitest";
import { fileDiff, planView } from "../test/editing";
import { historyEntry } from "../test/history";
import { resetHistory, useHistory } from "./state";

const FILE = { path: "/Users/demo/.claude/skills/release-notes/SKILL.md", name: "SKILL.md" };

beforeEach(() => resetHistory());

describe("useHistory", () => {
  describe("toList", () => {
    it("drops Show Changes and the review but keeps the file and the busy flag", () => {
      resetHistory({ file: FILE, changes: { entry: historyEntry(), diff: fileDiff() }, review: planView(), busy: true });

      useHistory.getState().toList();

      expect(useHistory.getState()).toMatchObject({ file: FILE, changes: null, review: null, busy: true });
    });
  });
});
