import { shownToasts } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetStore } from "../state/store";
import { editForm, skillDraft, text } from "../test/editing";
import { startEditing } from "./actions";
import { resetEditor, useEditor } from "./state";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  resetEditor();
});

describe("startEditing", () => {
  it("opens the editor on the form Rust builds for the row", async () => {
    const form = editForm({ id: "skill:release-notes", title: "Release Notes" });
    mocked.itemDraft.mockResolvedValue(form);

    await startEditing("skill:release-notes");

    expect(useEditor.getState().form).toEqual(form);
    expect(useEditor.getState().draft).toEqual(form.draft);
  });

  it("leaves the editor as it is while it holds unsaved changes", async () => {
    const open = editForm({ id: "skill:release-notes" });
    const edited = skillDraft({ name: text("Release Notes v2") });
    resetEditor({ form: open, draft: edited });
    mocked.itemDraft.mockResolvedValue(editForm({ id: "agent:reviewer", title: "Reviewer" }));

    await startEditing("agent:reviewer");

    expect(useEditor.getState().form).toEqual(open);
    expect(useEditor.getState().draft).toEqual(edited);
  });

  it("opens another row when the open one has no unsaved changes", async () => {
    const open = editForm({ id: "skill:release-notes" });
    resetEditor({ form: open, draft: open.draft });
    const other = editForm({ id: "agent:reviewer", title: "Reviewer" });
    mocked.itemDraft.mockResolvedValue(other);

    await startEditing("agent:reviewer");

    expect(useEditor.getState().form?.id).toBe("agent:reviewer");
  });

  it("says why in an error toast when the row can't be edited", async () => {
    mocked.itemDraft.mockRejectedValue({ kind: "invalid", message: "Managed settings are read-only", code: null });

    await startEditing("skill:release-notes");

    expect(useEditor.getState().form).toBeNull();
    expect(shownToasts().map((t) => t.message)).toEqual(["Can't edit this: Managed settings are read-only"]);
  });
});
