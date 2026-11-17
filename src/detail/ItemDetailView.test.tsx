import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ItemDetail, type SkillFile } from "../api";
import { resetList, useList } from "../list/state";
import { resetOperations, useOperations } from "../operations/state";
import { createQueryClient } from "../queries/queryClient";
import { goToItem as demoItem } from "../test/goTo";
import { itemDetail, paragraph } from "../test/itemDetail";
import { FOLDER_ID } from "../test/listView";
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
