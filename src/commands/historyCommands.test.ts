import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import type { ListRow } from "../api";
import { resetEditor } from "../editing/state";
import { resetHistory, useHistory } from "../history/state";
import { resetList } from "../list/state";
import { resetStore } from "../state/store";
import { editForm } from "../test/editing";
import { FOLDER_ID, FOLDER_PATH, SKILL_ID, SKILL_PATH, row } from "../test/listView";
import { HISTORY_COMMANDS } from "./historyCommands";
import { clearCommands, getCommand, registerCommands, runPageCommand } from "./registry";

const skill = () => row({ id: SKILL_ID, path: SKILL_PATH, icon: "skill", name: "Release Notes" });
const select = (selected: ListRow | null) => resetList({ selected: selected?.id ?? null, selectedRow: selected });
const enabled = () => getCommand("item.history")!.when?.() ?? true;

beforeEach(() => {
  vi.clearAllMocks();
  clearCommands();
  registerCommands(HISTORY_COMMANDS);
  resetStore();
  resetList();
  resetEditor();
  resetHistory();
});

describe("item.history", () => {
  it("is titled Show History…", () => {
    expect(getCommand("item.history")?.title).toBe("Show History…");
  });

  it("is disabled without a selected row", () => {
    expect(enabled()).toBe(false);
    expect(runPageCommand("item.history")).toBe(false);
  });

  it("is disabled for a row without a path", () => {
    select(row({ id: "mcp:docs", name: "docs", path: null }));

    expect(enabled()).toBe(false);
  });

  it("is disabled for a folder", () => {
    select(row({ id: FOLDER_ID, path: FOLDER_PATH, kind: "folder", icon: "folder", name: "skills" }));

    expect(enabled()).toBe(false);
  });

  it("is disabled while the selected row is being edited", () => {
    select(skill());
    const form = editForm();
    resetEditor({ form, draft: form.draft, check: form.check });

    expect(enabled()).toBe(false);
  });

  it("is disabled while a history is already open", () => {
    select(skill());
    resetHistory({ file: { path: SKILL_PATH, name: "Release Notes" } });

    expect(enabled()).toBe(false);
  });

  it("opens the history of the selected row's file", () => {
    select(skill());

    expect(enabled()).toBe(true);
    expect(runPageCommand("item.history")).toBe(true);

    expect(useHistory.getState().file).toEqual({ path: SKILL_PATH, name: "Release Notes" });
  });
});
