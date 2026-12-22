import { shownToasts } from "@burrow/ui";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type PlanView, type ReviewLayout } from "../api";
import { ReviewHost } from "../editing/ReviewHost";
import { resetEditor, useEditor } from "../editing/state";
import { resetStore } from "../state/store";
import { editForm, planView } from "../test/editing";
import { SKILL_ID } from "../test/listView";
import { ReviewSheet } from "./ReviewSheet";

const mocked = vi.mocked(api, true);

function renderReview(plan: PlanView = planView(), layout: ReviewLayout = "inline") {
  const form = editForm();
  resetEditor({ form, draft: form.draft, check: form.check, review: plan, layout });
  render(<ReviewHost />);
}

const toasts = () => shownToasts().map((t) => [t.kind, t.message]);
const apply = () => screen.getByRole("button", { name: "Apply" });
const layoutButton = (name: string) => within(screen.getByRole("radiogroup", { name: "Layout" })).getByRole("radio", { name });

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  resetEditor();
});

describe("ReviewSheet", () => {
  it("shows nothing while there is no plan", () => {
    render(<ReviewHost />);

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  describe("the plan", () => {
    it("names the plan and the file it changes", () => {
      renderReview();

      expect(screen.getByRole("dialog", { name: "Save Release Notes" })).toBeInTheDocument();
      expect(screen.getByText("~/.claude/skills/release-notes/SKILL.md")).toBeInTheDocument();
    });

    it("states the cost change in the footer", () => {
      renderReview();

      expect(screen.getByText("Every session ≈ 90 → 110 (+20)")).toBeInTheDocument();
    });

    it("shows the whole file inline, the removed line before the added one", () => {
      renderReview();

      const diff = screen.getByRole("table", { name: "Changes to ~/.claude/skills/release-notes/SKILL.md" });
      const lines = within(diff).getAllByRole("row");

      expect(lines.map((line) => line.textContent)).toEqual([
        "11---",
        "2−description: Drafts release notes.",
        "2+description: Drafts release notes from merged pull requests.",
        "33---",
      ]);
      expect(within(lines[1]).getByLabelText("removed")).toBeInTheDocument();
      expect(within(lines[2]).getByLabelText("added")).toBeInTheDocument();
    });

    it("shows old and new side by side in that layout", () => {
      renderReview(planView(), "sideBySide");

      const rows = within(screen.getByRole("table", { name: /^Changes to/ })).getAllByRole("row");

      expect(rows.map((row) => row.textContent)).toEqual([
        "1---1---",
        "2description: Drafts release notes.2description: Drafts release notes from merged pull requests.",
        "3---3---",
      ]);
    });

    it("leaves the empty side of a row without a counterpart blank", () => {
      const file = planView().files[0];
      renderReview(
        planView({ files: [{ ...file, rows: [{ left: null, right: { number: 1, text: "new line", changed: true } }], firstRow: 0 }] }),
        "sideBySide",
      );

      expect(within(screen.getByRole("table", { name: /^Changes to/ })).getByRole("row").textContent).toBe("1new line");
    });

    it("shows one diff per file of the plan", () => {
      const file = planView().files[0];
      renderReview(planView({ files: [file, { ...file, path: "/Users/demo/.claude/rules/style.md", displayPath: "~/.claude/rules/style.md" }] }));

      expect(screen.getAllByRole("table").map((table) => table.getAttribute("aria-label"))).toEqual([
        "Changes to ~/.claude/skills/release-notes/SKILL.md",
        "Changes to ~/.claude/rules/style.md",
      ]);
    });
  });

  describe("layout", () => {
    it.each([
      ["inline", "Inline", "Side by Side"],
      ["sideBySide", "Side by Side", "Inline"],
    ] as const)("marks %s as chosen when the layout is restored", (layout, chosen, other) => {
      renderReview(planView(), layout);

      expect(layoutButton(chosen)).toBeChecked();
      expect(layoutButton(other)).not.toBeChecked();
    });

    it("switches to side by side and remembers the choice in Rust", async () => {
      renderReview();

      await userEvent.click(layoutButton("Side by Side"));

      expect(layoutButton("Side by Side")).toBeChecked();
      expect(mocked.setReviewLayout).toHaveBeenCalledWith("sideBySide");
      expect(within(screen.getByRole("table", { name: /^Changes to/ })).getAllByRole("row")).toHaveLength(3);
    });

    it("switches back to inline", async () => {
      renderReview(planView(), "sideBySide");

      await userEvent.click(layoutButton("Inline"));

      expect(mocked.setReviewLayout).toHaveBeenCalledWith("inline");
      expect(within(screen.getByRole("table", { name: /^Changes to/ })).getAllByRole("row")).toHaveLength(4);
    });
  });

  describe("Back to Editor", () => {
    it("keeps the sheet and the plan when the scrim is pressed", async () => {
      renderReview();
      const dialog = screen.getByRole("dialog", { name: "Save Release Notes" });

      await userEvent.click(dialog.parentElement!);

      expect(screen.getByRole("dialog", { name: "Save Release Notes" })).toBeInTheDocument();
      expect(mocked.discardPlan).not.toHaveBeenCalled();
    });

    it("closes the sheet and drops the plan on its button", async () => {
      renderReview();

      await userEvent.click(screen.getByRole("button", { name: "Back to Editor" }));

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(mocked.discardPlan).toHaveBeenCalledWith("plan-1");
    });

    it("closes the sheet and drops the plan on Escape", async () => {
      renderReview();

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(mocked.discardPlan).toHaveBeenCalledWith("plan-1");
    });

    it("keeps the draft for further editing", async () => {
      renderReview();

      await userEvent.keyboard("{Escape}");

      expect(useEditor.getState().form?.id).toBe(SKILL_ID);
    });
  });

  describe("Apply", () => {
    it("applies the plan, closes the sheet and reports the saved file", async () => {
      renderReview();

      await userEvent.click(apply());

      expect(mocked.applyPlan).toHaveBeenCalledWith("plan-1");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(toasts()).toEqual([["success", "Saved ~/.claude/skills/release-notes/SKILL.md"]]);
    });

    it("applies on ⌘↩", async () => {
      renderReview();

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      expect(mocked.applyPlan).toHaveBeenCalledWith("plan-1");
    });

    it("goes on editing the saved file, read again from Rust", async () => {
      mocked.itemDraft.mockResolvedValue(editForm({ base: "base-2" }));
      renderReview();

      await userEvent.click(apply());

      expect(mocked.itemDraft).toHaveBeenCalledWith(SKILL_ID);
      await vi.waitFor(() => expect(useEditor.getState()).toMatchObject({ form: { base: "base-2" }, busy: false }));
    });

    it("closes the editor when the saved file can't be read again", async () => {
      mocked.itemDraft.mockRejectedValue({ kind: "not_found", message: "Gone", field: null });
      renderReview();

      await userEvent.click(apply());

      await vi.waitFor(() => expect(useEditor.getState().form).toBeNull());
    });

    it("shows Rust's reason, closes the sheet and keeps the draft when the file changed meanwhile", async () => {
      mocked.applyPlan.mockRejectedValue({ kind: "conflict", message: "The file changed since it was opened", field: null });
      renderReview();

      await userEvent.click(apply());

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(toasts()).toEqual([["error", "The file changed since it was opened"]]);
      expect(useEditor.getState()).toMatchObject({ form: { id: SKILL_ID }, busy: false });
    });
  });

  describe("for an operation", () => {
    const second = () => ({ ...planView().files[0], path: "/Users/demo/.claude/skills/release-notes-copy/SKILL.md", displayPath: "~/.claude/skills/release-notes-copy/SKILL.md" });
    const renderOperation = (plan: PlanView, onApply = vi.fn(), onBack = vi.fn()) => {
      render(<ReviewSheet plan={plan} busy={false} onApply={onApply} onBack={onBack} backLabel="Back" />);
      return { onApply, onBack };
    };

    it("names the back button after the sheet it returns to and calls back on it and on Escape", async () => {
      const { onBack } = renderOperation(planView());

      await userEvent.click(screen.getByRole("button", { name: "Back" }));
      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("button", { name: "Back to Editor" })).not.toBeInTheDocument();
      expect(onBack).toHaveBeenCalledTimes(2);
    });

    it("applies through the given handler on Apply and on ⌘↩", async () => {
      const { onApply } = renderOperation(planView());

      await userEvent.click(apply());
      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      expect(onApply).toHaveBeenCalledTimes(2);
    });

    it("counts the files in the header and gives each file its own head", () => {
      renderOperation(planView({ files: [planView().files[0], second()] }));

      expect(screen.getByText("2 files")).toBeInTheDocument();
      expect(screen.getAllByRole("heading", { level: 3 }).map((head) => head.textContent)).toEqual([
        "~/.claude/skills/release-notes/SKILL.md",
        "~/.claude/skills/release-notes-copy/SKILL.md",
      ]);
    });

    it("names the primary button after the change when the caller gives a label", async () => {
      const onApply = vi.fn();
      render(<ReviewSheet plan={planView()} busy={false} onApply={onApply} onBack={vi.fn()} backLabel="Cancel" applyLabel="Remove" />);

      await userEvent.click(screen.getByRole("button", { name: "Remove" }));

      expect(screen.queryByRole("button", { name: "Apply" })).not.toBeInTheDocument();
      expect(onApply).toHaveBeenCalled();
    });

    it("shows what happens to a file beside its path", () => {
      renderOperation(planView({ files: [{ ...planView().files[0], note: "Moved from ~/.claude/skills/old/SKILL.md" }] }));

      expect(screen.getByText("· Moved from ~/.claude/skills/old/SKILL.md")).toBeInTheDocument();
    });
  });

  describe("a plan that changes nothing", () => {
    it("says so, turns Apply off and doesn't apply on ⌘↩", async () => {
      renderReview(planView({ changed: false, cost: null, files: [] }));

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      expect(screen.getByText("Nothing changed")).toBeInTheDocument();
      expect(apply()).toBeDisabled();
      expect(mocked.applyPlan).not.toHaveBeenCalled();
    });
  });

  describe("while a plan is being applied", () => {
    it("turns Apply off", () => {
      const form = editForm();
      resetEditor({ form, draft: form.draft, review: planView(), busy: true });
      render(<ReviewHost />);

      expect(apply()).toBeDisabled();
    });
  });
});
