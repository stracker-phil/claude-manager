import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { ConfirmHost } from "../components/ConfirmSheet";
import { DetailPane } from "../detail/DetailPane";
import { DetailStrip } from "../detail/DetailStrip";
import { resetDetail } from "../detail/state";
import { resetList, useList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import type { createApiMock } from "../test/apiMock";
import { setText, typeAtEnd } from "../test/codeMirror";
import { editForm } from "../test/editing";
import { CLAUDE_MD_ID, SKILL_ID, listView } from "../test/listView";
import { resetEditor, useEditor } from "./state";
import { useEditorSync } from "./useEditorSync";

const mocked = vi.mocked(api, true) as ReturnType<typeof vi.mocked<typeof api>> & ReturnType<typeof createApiMock>;

function Sync() {
  useEditorSync();
  return null;
}

const view = listView();
const rows = view.sections[0].rows;
const skill = rows.find((r) => r.id === SKILL_ID)!;
const claudeMd = rows.find((r) => r.id === CLAUDE_MD_ID)!;

function renderWindow() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Sync />
      <DetailStrip view={view} />
      <DetailPane view={view} />
      <ConfirmHost />
    </QueryClientProvider>,
  );
}

const body = () => screen.findByRole("textbox", { name: "Body" });

async function startEditing() {
  const edit = screen.getByRole("button", { name: "Edit" });
  await waitFor(() => expect(edit).toBeEnabled());
  await userEvent.click(edit);
  await screen.findByRole("article", { name: "Editing Release Notes" });
}

const select = (row: typeof skill) => act(() => useList.getState().select(row));

beforeEach(() => {
  vi.clearAllMocks();
  mocked.itemDraft.mockImplementation(async (id: string) => editForm({ id }));
  resetStore();
  resetList({ selected: skill.id, selectedRow: skill });
  resetDetail();
  resetEditor();
});

describe("useEditorSync", () => {
  describe("the review layout", () => {
    it("restores the layout Rust remembered", async () => {
      mocked.reviewLayout.mockResolvedValue("sideBySide");

      renderWindow();

      await waitFor(() => expect(useEditor.getState().layout).toBe("sideBySide"));
    });

    it("keeps the default layout when Rust can't say", async () => {
      mocked.reviewLayout.mockRejectedValue({ kind: "io", message: "No ui.json", field: null });

      renderWindow();

      await waitFor(() => expect(mocked.reviewLayout).toHaveBeenCalled());
      expect(useEditor.getState().layout).toBe("inline");
    });
  });

  describe("unsaved changes", () => {
    it("tells Rust once the draft differs from what the editor opened with, and again when it is back", async () => {
      renderWindow();
      await startEditing();

      typeAtEnd(await body(), "x");
      await waitFor(() => expect(mocked.setUnsavedChanges).toHaveBeenLastCalledWith(true));

      setText(await body(),"Collect the merged pull requests and group them by area.");
      await waitFor(() => expect(mocked.setUnsavedChanges).toHaveBeenLastCalledWith(false));
    });

    it("says nothing while the draft is untouched", async () => {
      renderWindow();

      await startEditing();

      expect(mocked.setUnsavedChanges).not.toHaveBeenCalled();
    });
  });

  describe("selecting another row", () => {
    it("ends editing and shows the other row when nothing was changed", async () => {
      renderWindow();
      await startEditing();

      select(claudeMd);

      expect(useList.getState().selected).toBe(CLAUDE_MD_ID);
      expect(screen.queryByRole("article", { name: /^Editing/ })).not.toBeInTheDocument();
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    });

    describe("with changes", () => {
      async function changeThenSelectOther() {
        renderWindow();
        await startEditing();
        typeAtEnd(await body(), " More.");
        select(claudeMd);
      }

      it("stays on the edited row and asks first", async () => {
        await changeThenSelectOther();

        expect(await screen.findByRole("alertdialog", { name: "Discard your changes?" })).toBeInTheDocument();
        expect(useList.getState().selected).toBe(SKILL_ID);
        expect(await body()).toHaveTextContent("Collect the merged pull requests and group them by area. More.");
      });

      it("moves on to the other row, leaving the editor, when the owner discards", async () => {
        await changeThenSelectOther();

        await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Discard" }));

        await waitFor(() => expect(useList.getState().selected).toBe(CLAUDE_MD_ID));
        expect(useEditor.getState().form).toBeNull();
      });

      it("stays editing the same row, changes kept, when the owner cancels", async () => {
        await changeThenSelectOther();

        await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));

        expect(useList.getState().selected).toBe(SKILL_ID);
        expect(await body()).toHaveTextContent("Collect the merged pull requests and group them by area. More.");
      });
    });
  });

  describe("another environment", () => {
    it("ends editing when the selection changes", async () => {
      renderWindow();
      await startEditing();
      await waitFor(() => expect(mocked.on).toHaveBeenCalledWith("environment_changed", expect.any(Function)));

      await act(async () => mocked.emit("environment_changed", "selection"));

      expect(useEditor.getState().form).toBeNull();
    });

    it("keeps editing when the environment is only reloaded", async () => {
      renderWindow();
      await startEditing();
      await waitFor(() => expect(mocked.on).toHaveBeenCalledWith("environment_changed", expect.any(Function)));

      await act(async () => mocked.emit("environment_changed", "reload"));

      expect(useEditor.getState().form?.id).toBe(SKILL_ID);
    });
  });
});
