import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type EditForm } from "../api";
import { DetailPane } from "../detail/DetailPane";
import { resetDetail } from "../detail/state";
import { resetList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { typeAtEnd } from "../test/codeMirror";
import { SKILL_SPECS, editForm, flag, list, noErrors, skillDraft, text, textForm } from "../test/editing";
import { FILE_ID, SKILL_ID, filesView, listView } from "../test/listView";
import { resetEditor, useEditor } from "./state";

const mocked = vi.mocked(api, true);

const skillRow = () => listView().sections[0].rows.find((r) => r.id === SKILL_ID)!;
const fileRow = () => filesView().sections[0].rows.find((r) => r.id === FILE_ID)!;

async function renderEditor(form: EditForm = editForm(), row = skillRow(), view = listView()) {
  resetList({ selected: row.id, selectedRow: row });
  resetEditor({ form, draft: form.draft, check: form.check });
  render(
    <QueryClientProvider client={createQueryClient()}>
      <DetailPane view={view} />
    </QueryClientProvider>,
  );
  await screen.findByRole("article", { name: `Editing ${form.title}` });
}

beforeEach(() => {
  vi.clearAllMocks();
  resetList();
  resetDetail();
  resetEditor();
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

      const effort = screen.getByRole("combobox", { name: "Effort" });

      expect(effort.tagName).toBe("SELECT");
      expect(within(effort).getAllByRole("option").map((option) => option.textContent)).toEqual(["Not set", "low", "medium", "high"]);
    });

    it("sets a fixed enum from its menu", async () => {
      await renderEditor();

      await userEvent.selectOptions(screen.getByRole("combobox", { name: "Effort" }), "high");

      expect(screen.getByRole("combobox", { name: "Effort" })).toHaveValue("high");
    });

    it("keeps a value outside a fixed enum selectable so it isn't silently dropped", async () => {
      await renderEditor(editForm({ draft: skillDraft({ effort: text("extreme") }) }));

      const effort = screen.getByRole("combobox", { name: "Effort" });

      expect(effort).toHaveValue("extreme");
      expect(within(effort).getByRole("option", { name: "extreme" })).toBeInTheDocument();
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

      expect(toggle).toHaveAttribute("aria-checked", "false");
      expect(toggle).toBeEnabled();
      expect(screen.queryByRole("combobox", { name: "Disable Model Invocation" })).not.toBeInTheDocument();
    });

    it("reads an unset flag as on when the schema's default is on", async () => {
      const specs = SKILL_SPECS.map((spec) => (spec.key === "disable-model-invocation" ? { ...spec, default: true } : spec));
      await renderEditor(editForm({ specs }));

      expect(screen.getByRole("switch", { name: "Disable Model Invocation" })).toHaveAttribute("aria-checked", "true");
    });

    it("switches a flag on and off", async () => {
      await renderEditor();
      const toggle = screen.getByRole("switch", { name: "Disable Model Invocation" });

      await userEvent.click(toggle);
      expect(toggle).toHaveAttribute("aria-checked", "true");

      await userEvent.click(toggle);
      expect(toggle).toHaveAttribute("aria-checked", "false");
    });

    it("shows a flag that is on as switched on", async () => {
      await renderEditor(editForm({ draft: skillDraft({ "disable-model-invocation": flag(true) }) }));

      expect(screen.getByRole("switch", { name: "Disable Model Invocation" })).toHaveAttribute("aria-checked", "true");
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
      expect(within(row).getByRole("combobox", { name: "Effort" })).toBeInvalid();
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
