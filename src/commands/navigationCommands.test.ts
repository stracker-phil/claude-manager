import { beforeEach, describe, expect, it } from "vitest";
import { EMPTY_HISTORY, resetHistory, useHistory, type Place } from "../navigation/history";
import { resetList, useList } from "../list/state";
import { resetStore, useStore } from "../state/store";
import { NAVIGATION_COMMANDS } from "./navigationCommands";
import { clearCommands, getCommand, registerCommands, runPageCommand } from "./registry";

const place = (selected: string): Place => ({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected });
const enabled = (id: string) => getCommand(id)?.when?.() ?? true;

beforeEach(() => {
  clearCommands();
  registerCommands(NAVIGATION_COMMANDS);
  resetStore();
  resetList({ restored: true });
  resetHistory();
});

describe("navigation commands", () => {
  describe("history.back and history.forward", () => {
    it("are disabled while the history has nowhere to go", () => {
      expect(enabled("history.back")).toBe(false);
      expect(enabled("history.forward")).toBe(false);
      expect(runPageCommand("history.back")).toBe(false);
    });

    it("enable once there are places behind and ahead", () => {
      useHistory.setState({ back: [place("a")], current: place("b"), forward: [place("c")], visitedAt: 0 }, true);

      expect(enabled("history.back")).toBe(true);
      expect(enabled("history.forward")).toBe(true);
    });

    it("go back to the place before and forward again", () => {
      resetList({ restored: true, ...place("b") });
      useHistory.setState({ ...EMPTY_HISTORY, back: [place("a")], current: place("b") }, true);

      runPageCommand("history.back");
      expect(useList.getState().selected).toBe("a");

      runPageCommand("history.forward");
      expect(useList.getState().selected).toBe("b");
    });
  });

  it.each([
    ["palette.goTo", "@"],
    ["palette.projects", ":"],
  ])("%s opens the command palette with %s typed", (id, text) => {
    runPageCommand(id);

    expect(useStore.getState()).toMatchObject({ paletteOpen: true, paletteText: text });
  });
});
