import { MenuHost } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type DraftCheck, type EditForm, type Issue } from "../api";
import { DetailPane } from "../detail/DetailPane";
import { resetDetail } from "../detail/state";
import { resetIssues, useIssues } from "../issues/state";
import { resetList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { typeAtEnd, viewOf } from "../test/codeMirror";
import { SKILL_SPECS, editForm, flag, list, noErrors, skillDraft, text, textForm } from "../test/editing";
import { FILE_ID, SKILL_ID, filesView, listView } from "../test/listView";
import { resetEditor, useEditor } from "./state";

const mocked = vi.mocked(api, true);

/** A check the way Rust sends it: the flat issues, grouped by the form field they show under, the rest unplaced. */
function checkWith(issues: Issue[], errors: DraftCheck["errors"] = []): DraftCheck {
  const byField: { [key: string]: Issue[] } = {};
  const unplaced: Issue[] = [];
  for (const issue of issues) {
    if (issue.field) (byField[issue.field] ??= []).push(issue);
    else unplaced.push(issue);
  }
  return { errors, cost: null, issues, byField, unplaced };
}

const skillRow = () =>listView().sections[0].rows.find((r) => r.id === SKILL_ID)!;
const fileRow = () => filesView().sections[0].rows.find((r) => r.id === FILE_ID)!;

async function renderEditor(form: EditForm = editForm(), row = skillRow(), view = listView()) {
  resetList({ selected: row.id, selectedRow: row });
  resetEditor({ form, draft: form.draft, check: form.check });
  render(
    <QueryClientProvider client={createQueryClient()}>
      <DetailPane view={view} />
      <MenuHost />
    </QueryClientProvider>,
  );
  await screen.findByRole("article", { name: `Editing ${form.title}` });
}

beforeEach(() => {
  vi.clearAllMocks();
  resetList();
  resetDetail();
  resetEditor();
  resetIssues();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("ItemEditor", () => {
  describe("the head", () => {
    it("shows the type, source and Editing above the title field and the description", async () => {
      await renderEditor();

      const article = screen.getByRole("article", { name: "Editing Release Notes" });
      expect(await within(article).findByText("Skill · User · Editing")).toBeInTheDocument();
      expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("Release Notes");
      expect(screen.getByRole("textbox", { name: "Description" })).toHaveValue("Drafts release notes from merged pull requests.");
    });

    it("keeps the title as a heading when the title is the file's name", async () => {
      await renderEditor(textForm(), fileRow(), filesView());

      expect(screen.getByRole("heading", { name: "notes.md" })).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Name" })).not.toBeInTheDocument();
    });

    it("states the cost change Rust computed", async () => {
      await renderEditor(
        editForm({ check: { errors: [], cost: { before: { everySession: 90, whenUsed: 0 }, after: { everySession: 110, whenUsed: 0 }, counted: true, text: "Every session ≈ 90 → 110 (+20)" } } }),
      );

      expect(screen.getByText("Every session ≈ 90 → 110 (+20)")).toBeInTheDocument();
    });

    it("shows the file's path once, in the kind line above the title", async () => {
      await renderEditor();

      expect(screen.getAllByText("~/.claude/skills/release-notes/SKILL.md")).toHaveLength(1);
      expect(screen.getByText("~/.claude/skills/release-notes/SKILL.md")).toHaveAttribute("title");
    });
  });

  describe("field controls", () => {
    it("edits a text field in place", async () => {
      await renderEditor();

      await userEvent.type(screen.getByRole("textbox", { name: "Name" }), "-2");

      expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("Release Notes-2");
    });

    it("offers a fixed enum as a menu of its options and Not set", async () => {
      await renderEditor();

      await userEvent.click(screen.getByRole("button", { name: "Effort" }));

      const menu = within(screen.getByRole("menu", { name: "Effort" }));
      expect(menu.getAllByRole("menuitemradio").map((item) => item.textContent)).toEqual(["Not set", "low", "medium", "high"]);
      expect(menu.getByRole("menuitemradio", { name: "Not set" })).toHaveAttribute("aria-checked", "true");
    });

    it("sets a fixed enum from its menu", async () => {
      await renderEditor();
      expect(screen.getByRole("button", { name: "Effort" })).toHaveTextContent("Not set");

      await userEvent.click(screen.getByRole("button", { name: "Effort" }));
      await userEvent.click(screen.getByRole("menuitemradio", { name: "high" }));

      await userEvent.click(screen.getByRole("button", { name: "Effort" }));
      expect(screen.getByRole("menuitemradio", { name: "high" })).toHaveAttribute("aria-checked", "true");
    });

    it("keeps a value outside a fixed enum selectable so it isn't silently dropped", async () => {
      await renderEditor(editForm({ draft: skillDraft({ effort: text("extreme") }) }));

      await userEvent.click(screen.getByRole("button", { name: "Effort" }));

      expect(screen.getByRole("menuitemradio", { name: "extreme" })).toHaveAttribute("aria-checked", "true");
    });

    it("takes any text in an enum that allows custom values, suggesting the options", async () => {
      await renderEditor();

      const model = screen.getByRole("combobox", { name: "Model" });
      await userEvent.type(model, "claude-custom-1");

      expect(model.tagName).toBe("INPUT");
      expect(model).toHaveValue("claude-custom-1");
      const options = document.getElementById(model.getAttribute("list")!)!.querySelectorAll("option");
      expect([...options].map((option) => option.value)).toEqual(["sonnet", "opus", "haiku"]);
    });

    it("shows a flag as a switch that reads as the schema's default while unset", async () => {
      await renderEditor();

      const toggle = screen.getByRole("switch", { name: "Disable Model Invocation" });

      expect(toggle).not.toBeChecked();
      expect(toggle).toBeEnabled();
      expect(screen.queryByRole("button", { name: "Disable Model Invocation" })).not.toBeInTheDocument();
    });

    it("reads an unset flag as on when the schema's default is on", async () => {
      const specs = SKILL_SPECS.map((spec) => (spec.key === "disable-model-invocation" ? { ...spec, default: true } : spec));
      await renderEditor(editForm({ specs }));

      expect(screen.getByRole("switch", { name: "Disable Model Invocation" })).toBeChecked();
    });

    it("switches a flag on and off", async () => {
      await renderEditor();
      const toggle = screen.getByRole("switch", { name: "Disable Model Invocation" });

      await userEvent.click(toggle);
      expect(toggle).toBeChecked();

      await userEvent.click(toggle);
      expect(toggle).not.toBeChecked();
    });

    it("shows a flag that is on as switched on", async () => {
      await renderEditor(editForm({ draft: skillDraft({ "disable-model-invocation": flag(true) }) }));

      expect(screen.getByRole("switch", { name: "Disable Model Invocation" })).toBeChecked();
    });

    it("shows each field's key as the row header", async () => {
      await renderEditor();

      const table = screen.getByRole("table", { name: "Properties" });

      expect(within(table).getByRole("rowheader", { name: "disable-model-invocation" })).toBeInTheDocument();
      expect(within(table).getByRole("rowheader", { name: "allowed-tools" })).toBeInTheDocument();
      expect(within(table).queryByRole("rowheader", { name: "Allowed Tools" })).not.toBeInTheDocument();
    });

    it("shows a comma-separated field as tokens and adds one on a comma", async () => {
      await renderEditor();
      const table = screen.getByRole("table", { name: "Properties" });
      expect(within(table).getByText("Read")).toBeInTheDocument();
      expect(within(table).getByText("Grep")).toBeInTheDocument();

      await userEvent.type(within(table).getByRole("textbox", { name: "Allowed Tools" }), "Edit,");

      expect(within(table).getByRole("button", { name: "Remove Edit" })).toBeInTheDocument();
    });

    it("shows a list field's entries and removes one", async () => {
      await renderEditor(editForm({ draft: skillDraft({ paths: list("src/**", "docs/**") }) }));

      await userEvent.click(screen.getByRole("button", { name: "Remove src/**" }));

      expect(screen.queryByRole("button", { name: "Remove src/**" })).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Remove docs/**" })).toBeInTheDocument();
    });

    it("shows fields the schema doesn't know as they are, without an editor", async () => {
      await renderEditor();

      const kept = within(screen.getByRole("table", { name: "Properties" })).getByRole("row", { name: /x-team/ });

      expect(within(kept).getByText("docs")).toBeInTheDocument();
      expect(within(kept).queryByRole("textbox")).not.toBeInTheDocument();
    });

    it("edits the body in the source editor", async () => {
      await renderEditor();

      typeAtEnd(await screen.findByRole("textbox", { name: "Body" }), " More.");

      expect(screen.getByRole("textbox", { name: "Body" })).toHaveTextContent("Collect the merged pull requests and group them by area. More.");
      expect(useEditor.getState().draft).toEqual(skillDraft({}, "Collect the merged pull requests and group them by area. More."));
    });

    it("edits a file shown as text in one source editor", async () => {
      await renderEditor(textForm(), fileRow(), filesView());

      typeAtEnd(await screen.findByRole("textbox", { name: "Text" }), "Third line");

      expect(screen.getByRole("textbox", { name: "Text" })).toHaveTextContent("First lineSecond lineThird line");
      expect(useEditor.getState().draft).toEqual({ kind: "text", text: "First line\nSecond line\nThird line" });
      expect(screen.queryByRole("table", { name: "Properties" })).not.toBeInTheDocument();
    });

    it("colors a Markdown file's text as Markdown", async () => {
      await renderEditor(textForm({ draft: { kind: "text", text: "# Title\n" } }), fileRow(), filesView());
      await screen.findByRole("textbox", { name: "Text" });

      const heading = [...document.querySelectorAll(".syntax-heading")].map((span) => span.textContent).join("");
      expect(heading).toContain("Title");
    });

    it("leaves a file that isn't Markdown uncolored", async () => {
      await renderEditor(textForm({ displayPath: "~/.claude/settings.json", language: "plain", draft: { kind: "text", text: "# Title\n" } }), fileRow(), filesView());
      await screen.findByRole("textbox", { name: "Text" });

      expect(document.querySelector("[class*='syntax-']")).toBeNull();
    });
  });

  describe("errors", () => {
    it("shows Rust's message under the field and marks the field invalid", async () => {
      await renderEditor(editForm({ check: { errors: [{ field: "effort", message: "Choose one of the listed values" }], cost: null } }));

      const row = screen.getByRole("row", { name: /effort/ });

      expect(within(row).getByRole("alert")).toHaveTextContent("Choose one of the listed values");
      expect(within(row).getByRole("button", { name: "Effort" })).toHaveAttribute("aria-invalid", "true");
    });

    it.each([
      ["name", "Lowercase letters, digits and hyphens only", "Name"],
      ["description", "Keep it to one line", "Description"],
      ["body", "The body can't start with ---", "Body"],
    ])("shows the message for %s beside its field", async (field, message, label) => {
      await renderEditor(editForm({ check: { errors: [{ field, message }], cost: null } }));

      expect(screen.getByRole("alert")).toHaveTextContent(message);
      expect(await screen.findByRole("textbox", { name: label })).toBeInTheDocument();
    });

    it("marks the body invalid when Rust refuses it", async () => {
      await renderEditor(editForm({ check: { errors: [{ field: "body", message: "The body can't start with ---" }], cost: null } }));

      expect(await screen.findByRole("textbox", { name: "Body" })).toHaveAttribute("aria-invalid", "true");
    });

    it("marks a file's text invalid when Rust refuses it", async () => {
      await renderEditor(textForm({ check: { errors: [{ field: "text", message: "Not valid JSON" }], cost: null } }), fileRow(), filesView());

      expect(await screen.findByRole("textbox", { name: "Text" })).toHaveAttribute("aria-invalid", "true");
    });

    it("shows a file's error under its text", async () => {
      await renderEditor(textForm({ check: { errors: [{ field: "text", message: "Not valid JSON" }], cost: null } }), fileRow(), filesView());

      expect(screen.getByRole("alert")).toHaveTextContent("Not valid JSON");
    });
  });

  describe("warnings and hints", () => {
    const withIssues = (...issues: Issue[]) => editForm({ check: checkWith(issues) });
    const unknownTool: Issue = { message: "Unknown tool Grepp", severity: "warning", field: "allowed-tools" };
    const vague: Issue = { message: "Description sounds vague", severity: "hint", field: "description" };
    const badName: Issue = { message: "Name differs from its folder", severity: "warning", field: "name" };
    const brokenLink: Issue = { message: "Broken link: ../guides/testing.md", severity: "warning", field: "body", ranges: [{ from: 8, to: 18 }] };
    const stray: Issue = { message: "Applies to every file", severity: "hint", field: null };

    it("shows a warning in the property row it is about", async () => {
      await renderEditor(withIssues(unknownTool));

      const row = screen.getByRole("row", { name: /allowed-tools/ });

      expect(within(row).getByText("Unknown tool Grepp")).toHaveClass("edit-issue--warning");
    });

    it("shows a hint under the description and a warning under the name", async () => {
      await renderEditor(withIssues(vague, badName));

      expect(screen.getByRole("textbox", { name: "Description" }).nextElementSibling).toHaveTextContent("Description sounds vague");
      expect(screen.getByText("Description sounds vague")).toHaveClass("edit-issue--hint");
      expect(screen.getByRole("textbox", { name: "Name" }).nextElementSibling).toHaveTextContent("Name differs from its folder");
    });

    it("shows a warning about the body under the body", async () => {
      await renderEditor(withIssues(brokenLink));
      const body = await screen.findByRole("textbox", { name: "Body" });

      expect(body.closest(".edit-body")!.nextElementSibling).toHaveTextContent("Broken link: ../guides/testing.md");
    });

    it("shows an issue that belongs to no field in the head", async () => {
      await renderEditor(withIssues(stray));

      const message = screen.getByText("Applies to every file");

      expect(message).toHaveClass("edit-issue--hint");
      expect(message.closest("header")).toContainElement(screen.getByRole("textbox", { name: "Name" }));
    });

    it("shows an error once, as an alert, and not again as an unplaced issue", async () => {
      await renderEditor(editForm({ check: { errors: [{ field: "effort", message: "Choose one of the listed values" }], cost: null } }));

      expect(screen.getAllByText("Choose one of the listed values")).toHaveLength(1);
      expect(screen.getByRole("alert")).toHaveTextContent("Choose one of the listed values");
    });

    it("underlines the body's ranges in the issue's severity", async () => {
      await renderEditor(withIssues(brokenLink));
      await screen.findByRole("textbox", { name: "Body" });

      const underlined = [...document.querySelectorAll(".cm-issue--warning")].map((span) => span.textContent).join("");
      expect(underlined).toBe("the merged");
    });

    it("underlines a file's text for an issue about it", async () => {
      await renderEditor(
        textForm({ check: checkWith([{ message: "Broken link", severity: "hint", field: "text", ranges: [{ from: 0, to: 5 }] }]) }),
        fileRow(),
        filesView(),
      );
      await screen.findByRole("textbox", { name: "Text" });

      expect([...document.querySelectorAll(".cm-issue--hint")].map((span) => span.textContent).join("")).toBe("First");
    });

    it("shows what the next check answers", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      mocked.checkDraft.mockResolvedValue(checkWith([unknownTool]));
      await renderEditor();

      await userEvent.type(screen.getByRole("textbox", { name: "Description" }), "!");
      await vi.advanceTimersByTimeAsync(300);

      expect(await screen.findByText("Unknown tool Grepp")).toBeInTheDocument();
    });

    describe("Next Issue", () => {
      const goToNextIssue = () => act(() => useIssues.getState().next());

      it("publishes the errors before the warnings and hints for the edited row", async () => {
        await renderEditor(editForm({ check: checkWith([unknownTool, vague], [{ field: "effort", message: "Choose one of the listed values" }]) }));

        expect(useIssues.getState()).toMatchObject({
          row: SKILL_ID,
          issues: [{ message: "Choose one of the listed values", severity: "error", field: "effort" }, unknownTool, vague],
        });
      });

      it("includes the error a save was refused with", async () => {
        await renderEditor(withIssues(unknownTool));

        act(() => useEditor.getState().setSaveError({ field: "name", message: "Name is taken" }));

        expect(useIssues.getState().issues.map((issue) => issue.message)).toEqual(["Name is taken", "Unknown tool Grepp"]);
      });

      it.each([
        ["a menu", "button", "Effort", withIssues({ message: "Not for this model", severity: "warning", field: "effort" })],
        ["the title", "textbox", "Name", withIssues(badName)],
        ["the description", "textbox", "Description", withIssues(vague)],
        ["a field with an error", "button", "Effort", editForm({ check: { errors: [{ field: "effort", message: "Choose one of the listed values" }], cost: null } })],
      ] as const)("focuses the control of %s", async (_place, role, label, form) => {
        await renderEditor(form);

        goToNextIssue();

        expect(screen.getByRole(role, { name: label })).toHaveFocus();
      });

      it("selects the range of an issue about the body", async () => {
        await renderEditor(withIssues(brokenLink));
        const body = await screen.findByRole("textbox", { name: "Body" });

        goToNextIssue();

        await vi.waitFor(() => expect(viewOf(body).state.selection.main).toMatchObject({ from: 8, to: 18 }));
        expect(body).toHaveFocus();
      });

      it("selects the range again when the same issue is asked for twice", async () => {
        await renderEditor(withIssues(brokenLink));
        const body = await screen.findByRole("textbox", { name: "Body" });
        goToNextIssue();
        await vi.waitFor(() => expect(viewOf(body).state.selection.main).toMatchObject({ from: 8, to: 18 }));
        act(() => viewOf(body).dispatch({ selection: { anchor: 0 } }));

        goToNextIssue();

        await vi.waitFor(() => expect(viewOf(body).state.selection.main).toMatchObject({ from: 8, to: 18 }));
      });

      it("selects the start of the body for a body issue without a range", async () => {
        const unranged: Issue = { message: "Body is very long", severity: "hint", field: "body" };
        await renderEditor(withIssues(unranged));
        const body = await screen.findByRole("textbox", { name: "Body" });
        act(() => viewOf(body).dispatch({ selection: { anchor: 12 } }));

        goToNextIssue();

        await vi.waitFor(() => expect(viewOf(body).state.selection.main).toMatchObject({ from: 0, to: 0 }));
        expect(body).toHaveFocus();
      });

      it("scrolls to and washes the head's list of issues that belong to no field", async () => {
        await renderEditor(withIssues(stray));
        const list = screen.getByText("Applies to every file").closest(".edit-unplaced")!;

        goToNextIssue();

        expect(list).toHaveAttribute("data-flash");
      });
    });
  });

  describe("checking the draft", () => {
    it("asks Rust about the draft once typing pauses, then shows the errors and cost it answers", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      mocked.checkDraft.mockResolvedValue({
        errors: [{ field: "description", message: "Keep it to one line" }],
        cost: { before: { everySession: 90, whenUsed: 0 }, after: { everySession: 95, whenUsed: 0 }, counted: true, text: "Every session ≈ 90 → 95 (+5)" },
      });
      await renderEditor();

      await userEvent.type(screen.getByRole("textbox", { name: "Description" }), "!");
      expect(mocked.checkDraft).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(300);

      expect(mocked.checkDraft).toHaveBeenCalledWith(
        SKILL_ID,
        skillDraft({ description: text("Drafts release notes from merged pull requests.!") }),
      );
      expect(await screen.findByRole("alert")).toHaveTextContent("Keep it to one line");
      expect(screen.getByText("Every session ≈ 90 → 95 (+5)")).toBeInTheDocument();
    });

    it("ignores an answer for a draft that has changed since", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      let answer: (check: ReturnType<typeof noErrors>) => void = () => {};
      mocked.checkDraft.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
      await renderEditor();

      await userEvent.type(screen.getByRole("textbox", { name: "Description" }), "!");
      await vi.advanceTimersByTimeAsync(300);
      await userEvent.type(screen.getByRole("textbox", { name: "Description" }), "?");
      answer({ errors: [{ field: "description", message: "Stale error" }], cost: null });
      await vi.advanceTimersByTimeAsync(0);

      expect(screen.queryByText("Stale error")).not.toBeInTheDocument();
    });
  });
});
