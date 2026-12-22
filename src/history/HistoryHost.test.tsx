import { shownToasts, Toasts } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetEditor } from "../editing/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import type { createApiMock } from "../test/apiMock";
import { fileDiff, planView } from "../test/editing";
import { historyEntry } from "../test/history";
import { SKILL_PATH } from "../test/listView";
import { HistoryHost } from "./HistoryHost";
import { resetHistory, useHistory } from "./state";

const mocked = vi.mocked(api, true);

const FILE = { path: SKILL_PATH, name: "SKILL.md" };
const SAVED = historyEntry();
const CREATED = historyEntry({ id: "1763301900000-e5f6a7b8", when: "16 Nov 2026, 14:05", summary: "New skill Release Notes", change: "Created", others: 2 });
const revertPlan = (patch = {}) => planView({ id: "plan-revert", summary: "Revert Save Release Notes", ...patch });
const rowOf = (summary: string) => screen.getByText(summary).closest("li")!;

function renderHost(file: typeof FILE | null = FILE) {
  resetHistory({ file });
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <HistoryHost />
      <Toasts />
    </QueryClientProvider>,
  );
}

const toasts = () => shownToasts().map((t) => [t.kind, t.message]);

beforeEach(() => {
  vi.clearAllMocks();
  mocked.fileHistory.mockReset().mockResolvedValue([SAVED, CREATED]);
  mocked.historyChanges.mockReset().mockImplementation(async () => fileDiff());
  mocked.planRevert.mockReset().mockImplementation(async () => revertPlan());
  mocked.applyPlan.mockReset().mockResolvedValue(undefined);
  mocked.discardPlan.mockReset().mockResolvedValue(undefined);
  mocked.logError.mockReset().mockResolvedValue(undefined);
  resetStore();
  resetEditor();
  resetHistory();
});

describe("HistoryHost", () => {
  it("shows nothing while no file's history is open", () => {
    renderHost(null);

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  describe("the list", () => {
    it("asks Rust for the changes of the opened file", async () => {
      renderHost();
      await screen.findByRole("list", { name: "Changes" });

      expect(mocked.fileHistory).toHaveBeenCalledWith(SKILL_PATH);
    });

    it("titles the sheet History with the file's name", async () => {
      renderHost();

      expect(await screen.findByRole("dialog", { name: "History" })).toHaveTextContent("SKILL.md");
    });

    it("lists each change with its summary, time and what it did to the file", async () => {
      renderHost();
      await screen.findByRole("list", { name: "Changes" });

      expect(screen.getAllByRole("listitem")).toHaveLength(2);
      expect(rowOf("Save Release Notes")).toHaveTextContent("17 Nov 2026, 14:05 · Saved");
    });

    it("says how many other files a change touched", async () => {
      renderHost();
      await screen.findByRole("list", { name: "Changes" });

      expect(rowOf("New skill Release Notes")).toHaveTextContent("16 Nov 2026, 14:05 · Created · and 2 other files");
      expect(rowOf("Save Release Notes")).not.toHaveTextContent("other file");
    });

    it("says 1 other file in the singular", async () => {
      mocked.fileHistory.mockResolvedValue([historyEntry({ others: 1 })]);
      renderHost();

      expect(await screen.findByText(/and 1 other file$/)).toBeInTheDocument();
    });

    it("explains an empty history", async () => {
      mocked.fileHistory.mockResolvedValue([]);
      renderHost();

      expect(await screen.findByText("No changes to this file were made in Claude Manager yet.")).toBeInTheDocument();
      expect(screen.queryByRole("list", { name: "Changes" })).not.toBeInTheDocument();
    });

    it("alerts that the history could not be loaded, with Rust's message", async () => {
      mocked.fileHistory.mockRejectedValue({ kind: "io", message: "The history folder is unreadable", field: null });
      renderHost();

      const alert = await screen.findByRole("alert");
      expect(within(alert).getByText("Could not load the history")).toBeInTheDocument();
      expect(within(alert).getByText("The history folder is unreadable")).toBeInTheDocument();
    });

    it("closes with Done", async () => {
      renderHost();

      await userEvent.click(await screen.findByRole("button", { name: "Done" }));

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(useHistory.getState().file).toBeNull();
    });

    it("closes on Escape", async () => {
      renderHost();
      await screen.findByRole("list", { name: "Changes" });

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("turns Show Changes and Revert… off on every row while a comparison or plan is being made", async () => {
      renderHost();
      await screen.findByRole("list", { name: "Changes" });

      act(() => useHistory.getState().setBusy(true));

      for (const name of ["Show Changes", "Revert…"]) {
        for (const button of screen.getAllByRole("button", { name })) expect(button).toBeDisabled();
      }
    });
  });

  describe("Show Changes", () => {
    async function showChangesOf(summary: string) {
      await screen.findByRole("list", { name: "Changes" });
      await userEvent.click(within(rowOf(summary)).getByRole("button", { name: "Show Changes" }));
    }

    it("asks Rust to compare the file with what it held before the change", async () => {
      renderHost();

      await showChangesOf("New skill Release Notes");

      await waitFor(() => expect(mocked.historyChanges).toHaveBeenCalledWith(CREATED.id, SKILL_PATH));
    });

    it("shows the difference under the change's summary, with its time", async () => {
      renderHost();

      await showChangesOf("Save Release Notes");

      expect(await screen.findByRole("heading", { name: "Save Release Notes" })).toBeInTheDocument();
      expect(screen.getByRole("table", { name: "Changes to ~/.claude/skills/release-notes/SKILL.md" })).toHaveTextContent(
        "description: Drafts release notes from merged pull requests.",
      );
      expect(screen.getByText("17 Nov 2026, 14:05")).toBeInTheDocument();
    });

    it("says so when the file holds what it held before the change", async () => {
      mocked.historyChanges.mockResolvedValue(fileDiff({ added: 0, removed: 0 }));
      renderHost();

      await showChangesOf("Save Release Notes");

      expect(await screen.findByText("The file holds what it held before this change")).toBeInTheDocument();
    });

    it("returns to the list with Back", async () => {
      renderHost();
      await showChangesOf("Save Release Notes");

      await userEvent.click(await screen.findByRole("button", { name: "Back" }));

      expect(await screen.findByRole("list", { name: "Changes" })).toBeInTheDocument();
      expect(screen.queryByRole("table")).not.toBeInTheDocument();
    });

    it("returns to the list on Escape", async () => {
      renderHost();
      await showChangesOf("Save Release Notes");
      await screen.findByRole("table");

      await userEvent.keyboard("{Escape}");

      expect(await screen.findByRole("list", { name: "Changes" })).toBeInTheDocument();
    });

    it("stays on the list and says why when Rust can't make the comparison", async () => {
      mocked.historyChanges.mockRejectedValue({ kind: "not_found", message: "That change is gone", field: null });
      renderHost();

      await showChangesOf("Save Release Notes");

      await waitFor(() => expect(toasts()).toEqual([["error", "Can't show the changes: That change is gone"]]));
      expect(screen.getByRole("list", { name: "Changes" })).toBeInTheDocument();
      expect(within(rowOf("Save Release Notes")).getByRole("button", { name: "Show Changes" })).toBeEnabled();
    });

    it("plans the revert from the comparison", async () => {
      renderHost();
      await showChangesOf("Save Release Notes");

      await userEvent.click(await screen.findByRole("button", { name: "Revert…" }));

      expect(await screen.findByRole("heading", { name: "Revert Save Release Notes" })).toBeInTheDocument();
      expect(mocked.planRevert).toHaveBeenCalledWith(SAVED.id);
    });
  });

  describe("Revert…", () => {
    async function revert(summary = "Save Release Notes") {
      await screen.findByRole("list", { name: "Changes" });
      await userEvent.click(within(rowOf(summary)).getByRole("button", { name: "Revert…" }));
      await screen.findByRole("heading", { name: "Revert Save Release Notes" });
    }

    it("opens the review of the plan Rust made for that change", async () => {
      renderHost();

      await revert();

      expect(mocked.planRevert).toHaveBeenCalledWith(SAVED.id);
      expect(screen.getByRole("button", { name: "Apply" })).toBeEnabled();
      expect(screen.getByText("Every session ≈ 90 → 110 (+20)")).toBeInTheDocument();
    });

    it("applies the plan by its id, says what was done and closes", async () => {
      renderHost();
      await revert();

      await userEvent.click(screen.getByRole("button", { name: "Apply" }));

      await waitFor(() => expect(mocked.applyPlan).toHaveBeenCalledWith("plan-revert"));
      await waitFor(() => expect(toasts()).toEqual([["success", "Revert Save Release Notes"]]));
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("applies on ⌘↵", async () => {
      renderHost();
      await revert();

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      await waitFor(() => expect(mocked.applyPlan).toHaveBeenCalledWith("plan-revert"));
    });

    it("drops the plan and returns to the list with Back", async () => {
      renderHost();
      await revert();

      await userEvent.click(screen.getByRole("button", { name: "Back" }));

      expect(await screen.findByRole("list", { name: "Changes" })).toBeInTheDocument();
      expect(mocked.discardPlan).toHaveBeenCalledWith("plan-revert");
    });

    it("returns to Show Changes when the review was opened from there", async () => {
      renderHost();
      await screen.findByRole("list", { name: "Changes" });
      await userEvent.click(within(rowOf("Save Release Notes")).getByRole("button", { name: "Show Changes" }));
      await userEvent.click(await screen.findByRole("button", { name: "Revert…" }));
      await screen.findByRole("heading", { name: "Revert Save Release Notes" });

      await userEvent.click(screen.getByRole("button", { name: "Back" }));

      expect(await screen.findByRole("heading", { name: "Save Release Notes" })).toBeInTheDocument();
      expect(screen.getByRole("table")).toBeInTheDocument();
    });

    it("keeps Apply off when the revert would change nothing", async () => {
      mocked.planRevert.mockResolvedValue(revertPlan({ changed: false }));
      renderHost();
      await revert();

      expect(screen.getByRole("button", { name: "Apply" })).toBeDisabled();
      expect(screen.getByText("Nothing changed")).toBeInTheDocument();
    });

    it("says why when the file changed since and stays on the list", async () => {
      mocked.planRevert.mockRejectedValue({ kind: "conflict", message: "The file changed since this change", field: null });
      renderHost();
      await screen.findByRole("list", { name: "Changes" });

      await userEvent.click(within(rowOf("Save Release Notes")).getByRole("button", { name: "Revert…" }));

      await waitFor(() => expect(toasts()).toEqual([["error", "Can't revert this: The file changed since this change"]]));
      expect(screen.getByRole("list", { name: "Changes" })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Apply" })).not.toBeInTheDocument();
    });

    it("shows Rust's message, drops the plan and returns to the list when applying fails", async () => {
      mocked.applyPlan.mockRejectedValue({ kind: "conflict", message: "The file changed since the review", field: null });
      renderHost();
      await revert();

      await userEvent.click(screen.getByRole("button", { name: "Apply" }));

      await waitFor(() => expect(toasts()).toEqual([["error", "The file changed since the review"]]));
      expect(await screen.findByRole("list", { name: "Changes" })).toBeInTheDocument();
      expect(screen.getByRole("dialog", { name: "History" })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Apply" })).not.toBeInTheDocument();
      expect(mocked.discardPlan).toHaveBeenCalledWith("plan-revert");
    });

    it("lands on the list, not on Show Changes, when applying fails for a review opened from there", async () => {
      mocked.applyPlan.mockRejectedValue({ kind: "conflict", message: "The file changed since the review", field: null });
      renderHost();
      await screen.findByRole("list", { name: "Changes" });
      await userEvent.click(within(rowOf("Save Release Notes")).getByRole("button", { name: "Show Changes" }));
      await userEvent.click(await screen.findByRole("button", { name: "Revert…" }));
      await screen.findByRole("heading", { name: "Revert Save Release Notes" });

      await userEvent.click(screen.getByRole("button", { name: "Apply" }));

      expect(await screen.findByRole("list", { name: "Changes" })).toBeInTheDocument();
      expect(screen.queryByRole("table")).not.toBeInTheDocument();
    });
  });

  describe("when a change could not be kept", () => {
    it("shows Rust's message as an error toast, whatever is open", async () => {
      renderHost(null);
      await waitFor(() => expect(mocked.on).toHaveBeenCalledWith("history_failed", expect.any(Function)));

      await act(async () => (api as ReturnType<typeof createApiMock>).emit("history_failed", "The change was applied but not kept in the history"));

      expect(toasts()).toEqual([["error", "The change was applied but not kept in the history"]]);
    });
  });
});
