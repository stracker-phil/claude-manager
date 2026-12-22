import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ImportEntry, type ItemDetail } from "../api";
import { resetList, useList } from "../list/state";
import { resetPreview } from "../preview/state";
import { createQueryClient } from "../queries/queryClient";
import { useSessions } from "../sessions/state";
import { glossaryEntry } from "../test/goTo";
import { heading, itemDetail, paragraph } from "../test/itemDetail";
import { CLAUDE_MD_ID, FILE_ID, IMPORT_ID, SKILL_ID, SKILL_PATH, filesView, listView, row, section } from "../test/listView";
import { SESSION_ID, sessionDetail, toolEntry, turn } from "../test/sessions";
import { DetailPane } from "./DetailPane";
import { resetDetail } from "./state";

const mocked = vi.mocked(api, true);

const USER_GROUP = { kind: "group", key: "user" } as const;
const SELECT_HINT = "Select an item to see what it loads and what it costs.";
const skill = () => listView().sections[0].rows.find((r) => r.id === SKILL_ID)!;
const claudeMd = () => listView().sections[0].rows.find((r) => r.id === CLAUDE_MD_ID)!;

const importEntry = (patch: Partial<ImportEntry> = {}): ImportEntry => ({
  rowId: IMPORT_ID,
  fileRowId: "file:/Users/demo/.claude/CLAUDE.md",
  reference: "@docs/style.md",
  displayPath: "~/.claude/docs/style.md",
  depth: 0,
  problem: null,
  figure: "≈ 40",
  ...patch,
});

function renderPane(view = listView()) {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <DetailPane view={view} />
    </QueryClientProvider>,
  );
}

function showDetail(detail: Partial<ItemDetail>, selected = skill()) {
  resetList({ selected: selected.id, selectedRow: selected });
  mocked.itemDetail.mockResolvedValue(itemDetail({ id: selected.id, ...detail }));
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.itemDetail.mockImplementation(async (id: string) => itemDetail({ id }));
  resetList();
  resetDetail();
  resetPreview();
  useSessions.setState({ session: null });
});

describe("DetailPane", () => {
  describe("without an item", () => {
    it("asks for a selection when the selected row is no longer in the list", () => {
      resetList({ sidebar: USER_GROUP, selected: SKILL_ID, selectedRow: skill() });

      renderPane(listView({ sections: [section({ rows: [row({ id: "other", name: "Other" })] })] }));

      expect(screen.queryByRole("heading")).not.toBeInTheDocument();
      expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
    });

    it("asks for a selection when nothing is selected in a group", () => {
      resetList({ sidebar: USER_GROUP });

      renderPane();

      expect(screen.getByText("No item selected")).toBeInTheDocument();
      expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
    });

    it("asks for a selection before the list has arrived", () => {
      resetList({ sidebar: USER_GROUP, selected: SKILL_ID, selectedRow: skill() });

      render(
        <QueryClientProvider client={createQueryClient()}>
          <DetailPane view={undefined} />
        </QueryClientProvider>,
      );

      expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
    });

    it("asks for a selection while All Items is selected and no row is", () => {
      resetList({ sidebar: { kind: "all" } });

      renderPane();

      expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
    });

    it("shows the environment overview while the Environment entry is selected", async () => {
      resetList({ sidebar: { kind: "environment" } });

      renderPane();

      expect(await screen.findByRole("article", { name: "Environment" })).toBeInTheDocument();
      expect(screen.queryByText(SELECT_HINT)).not.toBeInTheDocument();
    });

    it("shows the session preview on the Sessions page while no session is selected", async () => {
      resetList({ sidebar: { kind: "sessionPreview" } });

      renderPane();

      expect(await screen.findByRole("article", { name: "Session Preview" })).toBeInTheDocument();
      expect(screen.queryByRole("article", { name: "Session" })).not.toBeInTheDocument();
    });

    it("shows the selected past session on the Sessions page instead of the preview", async () => {
      resetList({ sidebar: { kind: "sessionPreview" } });
      useSessions.setState({ session: SESSION_ID });

      renderPane();

      expect(await screen.findByRole("article", { name: "Session" })).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Tidy the release notes" })).toBeInTheDocument();
      expect(screen.queryByRole("article", { name: "Session Preview" })).not.toBeInTheDocument();
    });

    it("ignores a selected past session while another sidebar entry is selected", async () => {
      resetList({ sidebar: { kind: "environment" } });
      useSessions.setState({ session: SESSION_ID });

      renderPane();

      expect(await screen.findByRole("article", { name: "Environment" })).toBeInTheDocument();
      expect(screen.queryByRole("article", { name: "Session" })).not.toBeInTheDocument();
    });

    describe("with a group selected", () => {
      const scope = { kind: "Plugin", title: "acme-tools", lead: "Release helpers.", facts: [
        { label: "Status", value: "Off" },
        { label: "Folder", value: "~/.claude/plugins/acme-tools", code: true },
      ] };
      const PLUGIN_GROUP = { kind: "group", key: "plugin:acme-tools" } as const;

      it("shows the group's summary with its lead and facts", () => {
        resetList({ sidebar: PLUGIN_GROUP });

        renderPane(listView({ scope }));

        const article = screen.getByRole("article", { name: "acme-tools" });
        expect(within(article).getByRole("heading", { name: "acme-tools" })).toBeInTheDocument();
        expect(within(article).getByText("Release helpers.")).toBeInTheDocument();
        expect(within(article).getByText("Plugin")).toBeInTheDocument();
        expect(within(article).getByRole("table", { name: "Plugin" })).toBeInTheDocument();
        expect(within(article).getByRole("rowheader", { name: "Status" })).toBeInTheDocument();
        expect(within(article).getByRole("row", { name: /^Status\s*Off$/ })).toBeInTheDocument();
        expect(screen.queryByText(SELECT_HINT)).not.toBeInTheDocument();
      });

      it("shows a fact's value as code only when it is machine text", () => {
        resetList({ sidebar: PLUGIN_GROUP });

        renderPane(listView({ scope }));

        expect(screen.getByText("~/.claude/plugins/acme-tools").tagName).toBe("CODE");
        expect(screen.getByText("Off").tagName).toBe("TD");
      });

      it("leaves out the lead when the group has none", () => {
        resetList({ sidebar: PLUGIN_GROUP });

        renderPane(listView({ scope: { ...scope, lead: null } }));

        expect(screen.queryByText("Release helpers.")).not.toBeInTheDocument();
        expect(screen.getByRole("heading", { name: "acme-tools" })).toBeInTheDocument();
      });

      it("asks for a selection when the group has no summary", () => {
        resetList({ sidebar: PLUGIN_GROUP });

        renderPane(listView({ scope: undefined }));

        expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
      });

      it("shows the selected row's detail instead of the summary", async () => {
        showDetail({});
        resetList({ sidebar: PLUGIN_GROUP, selected: SKILL_ID, selectedRow: skill() });

        renderPane(listView({ scope }));

        expect(await screen.findByRole("heading", { name: "Release Notes" })).toBeInTheDocument();
        expect(screen.queryByRole("article", { name: "acme-tools" })).not.toBeInTheDocument();
      });
    });

    it("shows a selected item instead of the overview", async () => {
      showDetail({});

      renderPane();

      expect(await screen.findByRole("heading", { name: "Release Notes" })).toBeInTheDocument();
      expect(screen.queryByRole("article", { name: "Environment" })).not.toBeInTheDocument();
    });
  });

  describe("switching between past sessions", () => {
    const ACTIVITY = "Read 1 file";
    const SECOND_ID = "session-notes-2";

    beforeEach(() => {
      mocked.sessionDetail.mockImplementation(async (id: string) =>
        sessionDetail({
          id,
          title: id === SESSION_ID ? "Tidy the release notes" : "Fix the broken link check",
          turns: [turn({ activity: ACTIVITY, steps: [toolEntry("Read", "docs/style.md", "# Style")] })],
        }),
      );
      resetList({ sidebar: { kind: "sessionPreview" } });
      useSessions.setState({ session: SESSION_ID, level: "story" });
    });

    const switchTo = async (title: string) => {
      act(() => useSessions.getState().select(SECOND_ID));
      await screen.findByRole("heading", { name: title });
    };

    it("shows a turn folded again at the same position when the other session is shown", async () => {
      renderPane();
      await userEvent.click(await screen.findByRole("button", { name: ACTIVITY }));
      expect(screen.getByRole("button", { name: ACTIVITY })).toHaveAttribute("aria-expanded", "true");

      await switchTo("Fix the broken link check");

      expect(screen.getByRole("button", { name: ACTIVITY })).toHaveAttribute("aria-expanded", "false");
    });

    it("shows a tool step closed at the same position when the other session is shown", async () => {
      useSessions.setState({ level: "full" });
      renderPane();
      await userEvent.click(await screen.findByRole("button", { name: /^Read\s*docs\/style\.md/ }));
      expect(screen.getByRole("button", { name: /^Read\s*docs\/style\.md/ })).toHaveAttribute("aria-expanded", "true");

      await switchTo("Fix the broken link check");

      expect(screen.getByRole("button", { name: /^Read\s*docs\/style\.md/ })).toHaveAttribute("aria-expanded", "false");
    });
  });

  describe("the head", () => {
    it("shows the kind and source, short path, title, slug, lead, facts and load reason of the selected item", async () => {
      showDetail({});

      renderPane();

      expect(await screen.findByRole("heading", { name: "Release Notes" })).toBeInTheDocument();
      expect(screen.getByText("Skill · User")).toBeInTheDocument();
      expect(screen.getByText("~/.claude/skills/release-notes/SKILL.md")).toBeInTheDocument();
      expect(screen.getByText("release-notes")).toBeInTheDocument();
      expect(screen.getByText("Drafts release notes from merged pull requests.")).toBeInTheDocument();
      expect(screen.getByText("90 every session")).toBeInTheDocument();
      expect(screen.getByText("1.2k when used")).toBeInTheDocument();
      expect(screen.getByText("No issues")).toBeInTheDocument();
      expect(screen.getByText("Its description loads at session start; the rest when Claude or you use it")).toBeInTheDocument();
    });

    it("asks Rust for the detail of the selected row", async () => {
      showDetail({});

      renderPane();

      await screen.findByRole("heading", { name: "Release Notes" });
      expect(mocked.itemDetail).toHaveBeenCalledWith(SKILL_ID);
    });

    it("marks a read-only item next to its kind", async () => {
      showDetail({ readOnly: true });

      renderPane();

      expect(await screen.findByText("Skill · User · Read-only")).toBeInTheDocument();
    });

    it("leaves out the slug, lead, facts and load reason an item doesn't have", async () => {
      showDetail({ slug: null, lead: null, facts: null, loadReason: null });

      renderPane();

      await screen.findByRole("heading", { name: "Release Notes" });
      expect(screen.queryByText(/every session|when used|Not loaded|issue/)).not.toBeInTheDocument();
      expect(screen.queryByText("release-notes")).not.toBeInTheDocument();
    });

    it("states an item that loads nowhere as not loaded into context", async () => {
      showDetail({ facts: { costs: ["Not loaded into context"], counted: false, issues: "No issues", tone: null } });

      renderPane();

      expect(await screen.findByText("Not loaded into context")).toBeInTheDocument();
    });

    it("shows the notice and the state note as notes", async () => {
      showDetail({ notice: "Commands now merge into skills.", stateNote: "Shadowed by style (Project)" });

      renderPane();

      const notes = await screen.findAllByRole("note");
      expect(notes.map((note) => note.textContent)).toEqual(["Commands now merge into skills.", "Shadowed by style (Project)"]);
    });

    it("shows the folded path in the kind line with the full path in its tooltip", async () => {
      showDetail({ shortPath: "~/.claude/…/release-notes/SKILL.md" });

      renderPane();

      expect(await screen.findByText("~/.claude/…/release-notes/SKILL.md")).toHaveAttribute("title", SKILL_PATH);
    });
  });

  describe("the property table", () => {
    it("shows text, code, list and pairs values under their labels", async () => {
      showDetail({
        properties: [
          { key: "model", label: "Model", value: { kind: "text", text: "opus" } },
          { key: "command", label: "Command", value: { kind: "code", text: "bun run build" } },
          { key: "tools", label: "Tools", value: { kind: "list", items: ["Read", "Grep"], code: true } },
          {
            key: "env",
            label: "Environment",
            value: { kind: "pairs", pairs: [{ key: "REGION", value: "eu-west", masked: false }] },
          },
        ],
      });

      renderPane();

      const table = await screen.findByRole("table", { name: "Properties" });
      expect(within(table).getByRole("row", { name: /^Model\s*opus$/ })).toBeInTheDocument();
      expect(within(table).getByRole("row", { name: /^Command\s*bun run build$/ })).toBeInTheDocument();
      expect(within(within(table).getByRole("row", { name: /^Tools/ })).getAllByRole("listitem").map((chip) => chip.textContent)).toEqual([
        "Read",
        "Grep",
      ]);
      expect(within(table).getByRole("row", { name: /^Environment/ })).toHaveTextContent("REGIONeu-west");
    });

    it("shows a masked value as hidden without its text", async () => {
      showDetail({
        properties: [
          {
            key: "env",
            label: "Environment",
            value: {
              kind: "pairs",
              pairs: [
                { key: "API_TOKEN", value: "••••••", masked: true },
                { key: "REGION", value: "eu-west", masked: false },
              ],
            },
          },
        ],
      });

      renderPane();

      const hidden = await screen.findByLabelText("Hidden");
      expect(hidden).toHaveTextContent("••••••");
      expect(screen.getAllByLabelText("Hidden")).toHaveLength(1);
    });

    it("explains the Paths label and leaves the other labels without a tooltip", async () => {
      mocked.glossary.mockResolvedValue([glossaryEntry("property:paths", "Files the rule applies to.")]);
      showDetail({
        properties: [
          { key: "paths", label: "Paths", value: { kind: "list", items: ["src/**"], code: true } },
          { key: "model", label: "Model", value: { kind: "text", text: "opus" } },
        ],
      });

      renderPane();

      const table = await screen.findByRole("table", { name: "Properties" });
      await vi.waitFor(() => expect(within(table).getByRole("rowheader", { name: "Paths" })).toHaveAttribute("title", "Files the rule applies to."));
      expect(within(table).getByRole("rowheader", { name: "Model" })).not.toHaveAttribute("title");
    });

    it("shows no table for an item without properties", async () => {
      showDetail({});

      renderPane();

      await screen.findByRole("heading", { name: "Release Notes" });
      expect(screen.queryByRole("table")).not.toBeInTheDocument();
    });
  });

  describe("groups and body", () => {
    it("shows each group as a titled section with its rows, before the body", async () => {
      showDetail({
        groups: [
          { title: "Permissions", rows: [{ key: "allow", label: "Allow", value: { kind: "list", items: ["Read"], code: true } }] },
          { title: "Hooks", rows: [{ key: "pre", label: "PreToolUse", value: { kind: "code", text: "Edit → ./check.sh" } }] },
        ],
        body: [paragraph("Body text.")],
      });

      renderPane();

      const permissions = await screen.findByRole("region", { name: "Permissions" });
      expect(within(permissions).getByRole("heading", { name: "Permissions" })).toBeInTheDocument();
      expect(within(permissions).getByRole("table", { name: "Permissions" })).toHaveTextContent("Allow");
      expect(within(screen.getByRole("region", { name: "Hooks" })).getByText("Edit → ./check.sh")).toBeInTheDocument();
      const body = within(screen.getByRole("region", { name: "Content" })).getByText("Body text.");
      expect(permissions.compareDocumentPosition(body) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("renders the body as Markdown", async () => {
      showDetail({ body: [heading(1, "usage", "Usage"), paragraph("Run it weekly.")] });

      renderPane();

      expect(await screen.findByRole("heading", { name: /Usage$/ })).toBeInTheDocument();
      expect(screen.getByText("Run it weekly.")).toBeInTheDocument();
    });

    it("shows the raw source instead of groups and body while Show Source is on", async () => {
      showDetail({
        body: [paragraph("Rendered text.")],
        groups: [{ title: "General", rows: [{ key: "a", label: "Alpha", value: { kind: "text", text: "1" } }] }],
        source: { text: "# Raw heading\nRaw text", language: "markdown" },
      });
      resetDetail({ showSource: true });

      renderPane();

      expect(await screen.findByLabelText("Source")).toHaveTextContent("# Raw heading Raw text");
      expect(screen.queryByText("Rendered text.")).not.toBeInTheDocument();
      expect(screen.queryByRole("region", { name: "General" })).not.toBeInTheDocument();
    });

    it("keeps showing the rendered body while Show Source is on but the item has no source", async () => {
      showDetail({ body: [paragraph("Rendered text.")], source: null });
      resetDetail({ showSource: true });

      renderPane();

      expect(await screen.findByText("Rendered text.")).toBeInTheDocument();
      expect(screen.queryByLabelText("Source")).not.toBeInTheDocument();
    });
  });

  describe("imports", () => {
    it("explains what an import is in the section's title", async () => {
      mocked.glossary.mockResolvedValue([glossaryEntry("import", "A file a CLAUDE.md pulls in with @.")]);
      showDetail({ imports: [importEntry()] }, claudeMd());

      renderPane();

      await vi.waitFor(() => expect(screen.getByRole("heading", { name: "Imports" })).toHaveAttribute("title", "A file a CLAUDE.md pulls in with @."));
    });

    it("lists each import with what is wrong with it, or its path", async () => {
      showDetail(
        {
          imports: [
            importEntry(),
            importEntry({ rowId: "import:nested", reference: "@docs/missing.md", problem: "Missing", depth: 1, figure: "" }),
          ],
        },
        claudeMd(),
      );

      renderPane();

      const imports = await screen.findByRole("region", { name: "Imports" });
      expect(within(imports).getByRole("button", { name: /@docs\/style\.md/ })).toHaveTextContent("~/.claude/docs/style.md");
      expect(within(imports).getByRole("button", { name: /@docs\/missing\.md/ })).toHaveTextContent("Missing");
    });

    it("selects the import's row in Sources mode when it is clicked", async () => {
      showDetail({ imports: [importEntry()] }, claudeMd());
      renderPane();

      await userEvent.click(await screen.findByRole("button", { name: /@docs\/style\.md/ }));

      expect(useList.getState().selected).toBe(IMPORT_ID);
    });

    it("selects the import's file row in Files mode when it is clicked", async () => {
      const claudeMdFile = filesView().sections[0].rows[2];
      showDetail({ imports: [importEntry({ fileRowId: FILE_ID })] }, claudeMdFile);
      resetList({ mode: "files", selected: claudeMdFile.id, selectedRow: claudeMdFile });
      renderPane(filesView());

      await userEvent.click(await screen.findByRole("button", { name: /@docs\/style\.md/ }));

      expect(useList.getState().selected).toBe(FILE_ID);
    });

    it("disables an import the list shows no row for", async () => {
      showDetail({ imports: [importEntry({ rowId: "import:other", fileRowId: "file:/elsewhere" })] }, claudeMd());

      renderPane();

      expect(await screen.findByRole("button", { name: /@docs\/style\.md/ })).toBeDisabled();
    });
  });

  describe("when Rust cannot show the row", () => {
    it("says the item is no longer in the environment on a not_found error", async () => {
      resetList({ selected: SKILL_ID, selectedRow: skill() });
      mocked.itemDetail.mockRejectedValue({ kind: "not_found", message: "No such item", field: null });

      renderPane();

      expect(await screen.findByText("This is no longer in the environment.")).toBeInTheDocument();
      expect(screen.queryByRole("heading")).not.toBeInTheDocument();
    });

    it("alerts that the item could not be loaded, with the error's own message, for any other error", async () => {
      resetList({ selected: SKILL_ID, selectedRow: skill() });
      mocked.itemDetail.mockRejectedValue({ kind: "io", message: "Disk not readable" });

      renderPane();

      const alert = await screen.findByRole("alert");
      expect(within(alert).getByText("Could not load the item")).toBeInTheDocument();
      expect(within(alert).getByText("Disk not readable")).toBeInTheDocument();
      expect(screen.queryByText("This is no longer in the environment.")).not.toBeInTheDocument();
    });
  });
});
