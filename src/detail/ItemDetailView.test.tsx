import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Issue, type ItemDetail, type SkillFile } from "../api";
import { resetIssues, useIssues } from "../issues/state";
import { resetList, useList } from "../list/state";
import { resetOperations, useOperations } from "../operations/state";
import { createQueryClient } from "../queries/queryClient";
import { goToItem as demoItem } from "../test/goTo";
import { itemDetail, paragraph } from "../test/itemDetail";
import { FOLDER_ID, SKILL_ID } from "../test/listView";
import { newFileForm } from "../test/operations";
import { ItemDetailView } from "./ItemDetailView";
import { resetDetail } from "./state";

const mocked = vi.mocked(api, true);

const REFERENCE_FILE_ID = "file:/Users/demo/.claude/skills/release-notes/references/style.md";
const skillFile = (patch: Partial<SkillFile> = {}): SkillFile => ({
  label: "references/style.md",
  size: "2.4 KB",
  target: demoItem({
    id: REFERENCE_FILE_ID,
    places: { sources: null, types: null, files: "user", item: null, file: REFERENCE_FILE_ID },
  }),
  ...patch,
});

function renderView(detail: Partial<ItemDetail> = {}) {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <ItemDetailView detail={itemDetail(detail)} importRow={() => undefined} onSelectRow={() => {}} />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetList({ restored: true, mode: "sources", sidebar: { kind: "group", key: "user" } });
  resetDetail();
  resetOperations();
  resetIssues();
});

describe("ItemDetailView", () => {
  describe("the body caption", () => {
    it("names the body section by the caption's label and shows its tokens", () => {
      renderView({ body: [paragraph("Collect the merged pull requests.")], bodyCaption: { label: "Instructions", tokens: "687 tokens" } });

      const body = screen.getByRole("region", { name: "Instructions" });

      expect(within(body).getByText("Instructions")).toBeInTheDocument();
      expect(within(body).getByText("687 tokens")).toBeInTheDocument();
      expect(within(body).getByText("Collect the merged pull requests.")).toBeInTheDocument();
    });

    it("names the body section Content when there is no caption", () => {
      renderView({ body: [paragraph("Plain text.")], bodyCaption: null });

      const body = screen.getByRole("region", { name: "Content" });

      expect(within(body).getByText("Plain text.")).toBeInTheDocument();
    });

    it("shows no body section for an empty body", () => {
      renderView({ body: [], bodyCaption: null });

      expect(screen.queryByRole("region", { name: "Content" })).not.toBeInTheDocument();
    });
  });

  describe("issues", () => {
    const issueAt = (field: string | null): Issue => ({ message: `Problem with ${field ?? "nothing"}`, severity: "warning", field });
    const detailWithIssues = (issues: Issue[]): Partial<ItemDetail> => ({
      facts: { costs: ["90 every session"], counted: true, issues: `${issues.length} issues`, tone: "warning" },
      issues,
      properties: [{ key: "allowed-tools", label: "Allowed Tools", showsKey: true, value: { kind: "text", text: "Read, Grepp" } }],
      body: [paragraph("Collect the merged pull requests.")],
      bodyCaption: { label: "Instructions", tokens: "687 tokens" },
    });
    const goToNextIssue = () => act(() => useIssues.getState().next());

    it("publishes its issues for the shown row and withdraws them when it goes away", () => {
      const issues = [issueAt("allowed-tools"), issueAt("body")];
      const { unmount } = renderView(detailWithIssues(issues));

      expect(useIssues.getState()).toMatchObject({ row: SKILL_ID, issues });

      unmount();

      expect(useIssues.getState()).toMatchObject({ row: null, issues: [] });
    });

    it.each([
      ["a property", "allowed-tools", () => screen.getByRole("row", { name: /allowed-tools/ })],
      ["the title", "name", () => screen.getByRole("heading", { name: "Release Notes" })],
      ["the lead", "description", () => screen.getByText("Drafts release notes from merged pull requests.")],
      ["the body caption", "body", () => screen.getByText("Instructions").parentElement!],
      ["the issue count, for a field without a place here", "model", () => screen.getByRole("button", { name: "1 issues" })],
      ["the issue count, for an issue without a field", null, () => screen.getByRole("button", { name: "1 issues" })],
    ])("washes %s when Next Issue goes to an issue about %s", (_place, field, target) => {
      renderView(detailWithIssues([issueAt(field)]));
      expect(target()).not.toHaveAttribute("data-flash");

      goToNextIssue();

      expect(target()).toHaveAttribute("data-flash");
    });

    it("washes one place per Next Issue, in the issues' order", () => {
      renderView(detailWithIssues([issueAt("name"), issueAt("body")]));
      const title = () => screen.getByRole("heading", { name: "Release Notes" });
      const caption = () => screen.getByText("Instructions").parentElement!;

      goToNextIssue();
      expect(title()).toHaveAttribute("data-flash");
      expect(caption()).not.toHaveAttribute("data-flash");

      goToNextIssue();
      expect(caption()).toHaveAttribute("data-flash");
    });

    it("does not replay a Next Issue made before it was mounted", () => {
      useIssues.getState().publish(SKILL_ID, [issueAt("name")]);
      useIssues.getState().next();

      renderView(detailWithIssues([issueAt("name")]));

      expect(screen.getByRole("heading", { name: "Release Notes" })).not.toHaveAttribute("data-flash");
    });
  });

  it("shows the path once, in the header, and not again below the content", () => {
    renderView({ body: [paragraph("Text.")] });

    expect(screen.getAllByText("~/.claude/skills/release-notes/SKILL.md")).toHaveLength(1);
  });

  describe("files in a skill", () => {
    const section = () => screen.getByRole("region", { name: "Files in this skill" });

    it("is left out for an item without files and without a folder to add to", () => {
      renderView({ files: [], newFileRow: null });

      expect(screen.queryByRole("region", { name: "Files in this skill" })).not.toBeInTheDocument();
    });

    it("lists each file with its size", () => {
      renderView({ files: [skillFile(), skillFile({ label: "scripts/check.sh", size: "310 B", target: demoItem({ id: "file:check" }) })], newFileRow: "folder:skill" });

      expect(within(section()).getByRole("button", { name: /references\/style\.md/ })).toHaveTextContent("2.4 KB");
      expect(within(section()).getByRole("button", { name: /scripts\/check\.sh/ })).toHaveTextContent("310 B");
    });

    it("says only SKILL.md exists while the list is empty but files can be added", () => {
      renderView({ files: [], newFileRow: "folder:skill" });

      expect(within(section()).getByText(/Only SKILL\.md so far/)).toBeInTheDocument();
    });

    it("shows a file in Files mode when its row is clicked", async () => {
      renderView({ files: [skillFile()], newFileRow: "folder:skill" });

      await userEvent.click(within(section()).getByRole("button", { name: /references\/style\.md/ }));

      expect(useList.getState()).toMatchObject({ mode: "files", selected: REFERENCE_FILE_ID });
    });

    it("opens the New File sheet on the skill's folder row", async () => {
      mocked.newFileForm.mockResolvedValue(newFileForm({ row: FOLDER_ID }));
      renderView({ files: [skillFile()], newFileRow: FOLDER_ID });

      await userEvent.click(within(section()).getByRole("button", { name: "New File in this skill…" }));

      expect(mocked.newFileForm).toHaveBeenCalledWith(FOLDER_ID);
      await vi.waitFor(() => expect(useOperations.getState().sheet).toMatchObject({ kind: "newFile", form: { row: FOLDER_ID } }));
    });

    it("keeps the New File button, off, for a skill the app can't write", async () => {
      renderView({ files: [skillFile()], newFileRow: null });
      const button = within(section()).getByRole("button", { name: "New File in this skill…" });

      expect(button).toBeDisabled();
      await userEvent.click(button);
      expect(mocked.newFileForm).not.toHaveBeenCalled();
    });
  });
});
