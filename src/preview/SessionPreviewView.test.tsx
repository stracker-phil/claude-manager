import { shownToasts } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type PreviewBlock, type PreviewSegment } from "../api";
import { resetList, useList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { CLAUDE_MD_ID, listView } from "../test/listView";
import { link, previewBlock, previewLayer, sessionPreview } from "../test/overview";
import { resetStore } from "../state/store";
import { SessionPreviewView } from "./SessionPreviewView";
import { resetPreview } from "./state";

const mocked = vi.mocked(api, true);

function renderPreview(view = listView()) {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <SessionPreviewView view={view} />
    </QueryClientProvider>,
  );
}

const layer = (name: RegExp) => screen.findByRole("button", { name });
const resetPreviewButton = () => screen.getByText("Reset Preview");

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.sessionPreview.mockImplementation(async () => sessionPreview());
  resetList();
  resetPreview();
});

describe("SessionPreviewView", () => {
  it("renders nothing before the preview is read", () => {
    mocked.sessionPreview.mockReturnValue(new Promise(() => {}));

    const { container } = renderPreview();

    expect(container).toBeEmptyDOMElement();
  });

  it("shows the total with its window shares", async () => {
    renderPreview();

    expect(await screen.findByRole("heading", { name: "≈ 18.4k tokens" })).toBeInTheDocument();
    expect(screen.getByText("9% of 200k")).toBeInTheDocument();
    expect(screen.queryByText(/in this preview/)).not.toBeInTheDocument();
  });

  it("shows the delta while the preview differs from the real session", async () => {
    mocked.sessionPreview.mockImplementation(async () => sessionPreview({ delta: "−2.4k", change: "≈ 18.4k → 16k" }));

    renderPreview();

    expect(await screen.findByText(/−2\.4k in this preview/)).toBeInTheDocument();
  });

  it("shows the lead Rust provides", async () => {
    mocked.sessionPreview.mockImplementation(async () => sessionPreview({ lead: "Switch a source off to compare." }));

    renderPreview();

    expect(await screen.findByText("Switch a source off to compare.")).toBeInTheDocument();
  });

  describe("blocks", () => {
    it("lists the blocks in order, each with subtitle and cost", async () => {
      renderPreview();

      const blocks = within(await screen.findByRole("list", { name: "Blocks" })).getAllByRole("listitem");
      expect(blocks).toHaveLength(2);
      expect(blocks[0]).toHaveTextContent("Claude Code");
      expect(blocks[0]).toHaveTextContent("System prompt and built-in tools");
      expect(blocks[0]).toHaveTextContent("≈ 16k");
      expect(blocks[1]).toHaveTextContent("CLAUDE.md");
      expect(blocks[1]).toHaveTextContent("≈ 420");
    });

    it("shows a block without an item as plain text", async () => {
      renderPreview();

      const blocks = within(await screen.findByRole("list", { name: "Blocks" }));
      expect(blocks.queryByRole("button", { name: /Claude Code/ })).not.toBeInTheDocument();
    });

    it("selects the block's row on click and disables a block whose row the list does not show", async () => {
      mocked.sessionPreview.mockImplementation(async () =>
        sessionPreview({
          blocks: [
            previewBlock({ key: "item", title: "CLAUDE.md", link: sessionPreview().blocks[1].link, category: "contextFiles" }),
            previewBlock({ key: "other", title: "Hidden", link: { label: "Hidden", detail: "", places: { sources: null, types: null, files: null, item: "rule:none", file: null } } }),
          ],
        }),
      );
      renderPreview();

      const blocks = await screen.findByRole("list", { name: "Blocks" });
      expect(within(blocks).getByRole("button", { name: /Hidden/ })).toBeDisabled();
      await userEvent.click(within(blocks).getByRole("button", { name: /CLAUDE\.md/ }));
      expect(useList.getState().selected).toBe(CLAUDE_MD_ID);
    });
  });

  describe("a block's link on the Sessions page", () => {
    it("switches the sidebar to All and selects the row, since the list pane holds sessions there", async () => {
      resetList({ sidebar: { kind: "sessionPreview" } });
      renderPreview();

      const blocks = await screen.findByRole("list", { name: "Blocks" });
      await userEvent.click(within(blocks).getByRole("button", { name: /CLAUDE\.md/ }));

      expect(useList.getState().sidebar).toEqual({ kind: "all" });
      expect(useList.getState().selected).toBe(CLAUDE_MD_ID);
    });

    it("keeps the sidebar where it is on another page", async () => {
      resetList({ sidebar: { kind: "group", key: "user" } });
      renderPreview();

      const blocks = await screen.findByRole("list", { name: "Blocks" });
      await userEvent.click(within(blocks).getByRole("button", { name: /CLAUDE\.md/ }));

      expect(useList.getState().sidebar).toEqual({ kind: "group", key: "user" });
      expect(useList.getState().selected).toBe(CLAUDE_MD_ID);
    });
  });

  describe("block text", () => {
    const withContent = (patch: Partial<PreviewBlock>) =>
      mocked.sessionPreview.mockImplementation(async () => sessionPreview({ blocks: [previewBlock({ key: "memory", title: "Memory", ...patch })] }));
    const importedStyle: PreviewSegment = {
      kind: "imported",
      reference: "@docs/style.md",
      path: "~/notes/docs/style.md",
      amount: "120",
      link: link("docs/style.md", "import:demo", { detail: "imported" }),
      content: [{ kind: "text", text: "Keep headings short." }],
    };

    it("shows plain text and an imported file with its amount and own text", async () => {
      withContent({ content: [{ kind: "text", text: "Run it weekly, then:\n" }, importedStyle] });

      renderPreview();

      expect(await screen.findByText(/Run it weekly/)).toBeInTheDocument();
      const imported = screen.getByLabelText("Imported @docs/style.md");
      expect(within(imported).getByRole("button", { name: /docs\/style\.md/ })).toHaveTextContent("120");
      expect(within(imported).getByText("Keep headings short.")).toBeInTheDocument();
    });

    it.each(["Run with $ARGUMENTS now", "Status: !`git status`"])("shows %s as plain text without a hint", async (text) => {
      withContent({ content: [{ kind: "text", text }] });

      renderPreview();

      expect(await screen.findByText(text)).not.toHaveAttribute("title");
    });

    it("shows nested imports inside their parent", async () => {
      withContent({ content: [{ ...importedStyle, content: [{ ...importedStyle, reference: "@docs/voice.md", content: [{ kind: "text", text: "Be kind." }] }] }] });

      renderPreview();

      const outer = await screen.findByLabelText("Imported @docs/style.md");
      expect(within(within(outer).getByLabelText("Imported @docs/voice.md")).getByText("Be kind.")).toBeInTheDocument();
    });

    it("shows the note below the text", async () => {
      withContent({ content: [{ kind: "text", text: "Line one" }], note: "12 lines left out" });

      renderPreview();

      expect(await screen.findByText("12 lines left out")).toBeInTheDocument();
    });

    it("hides the text and the note when the chevron is clicked, and shows them again on the second click", async () => {
      withContent({ content: [{ kind: "text", text: "Line one" }], note: "12 lines left out" });
      renderPreview();
      await screen.findByText("Line one");

      const chevron = screen.getByRole("button", { name: "Text of Memory" });
      expect(chevron).toHaveAttribute("aria-expanded", "true");

      await userEvent.click(chevron);
      expect(screen.queryByText("Line one")).not.toBeInTheDocument();
      expect(screen.queryByText("12 lines left out")).not.toBeInTheDocument();
      expect(chevron).toHaveAttribute("aria-expanded", "false");

      await userEvent.click(chevron);
      expect(screen.getByText("Line one")).toBeInTheDocument();
      expect(chevron).toHaveAttribute("aria-expanded", "true");
    });

    it("starts a block that was folded earlier folded", async () => {
      withContent({ content: [{ kind: "text", text: "Line one" }] });
      resetPreview({ folded: ["memory"] });

      renderPreview();

      expect(await screen.findByRole("button", { name: "Text of Memory" })).toHaveAttribute("aria-expanded", "false");
      expect(screen.queryByText("Line one")).not.toBeInTheDocument();
    });

    it("keeps the chevron's slot but hides it for a block without text", async () => {
      withContent({ content: [] });

      renderPreview();

      expect(await screen.findByLabelText("Text of Memory")).not.toBeVisible();
    });
  });

  describe("layers", () => {
    it("shows each source as a pressed switch with its amount and its hint as the title", async () => {
      renderPreview();

      const user = await layer(/User/);
      expect(user).toHaveAttribute("aria-pressed", "true");
      expect(user).toHaveAttribute("title", "Preview the session without User");
      expect(screen.getByRole("button", { name: /Project/ })).toHaveTextContent("60");
    });

    it("asks Rust to include or leave out a source when its switch is clicked", async () => {
      renderPreview();

      await userEvent.click(await layer(/^User/));

      expect(mocked.runCommand).toHaveBeenCalledWith("preview:include:user");
    });

    it("shows a switched-off source as not pressed", async () => {
      mocked.sessionPreview.mockImplementation(async () => sessionPreview({ layers: [previewLayer({ on: false })] }));

      renderPreview();

      expect(await layer(/User/)).toHaveAttribute("aria-pressed", "false");
    });

    it("shows a turned-off plugin as not pressed, with the hint that turns it on", async () => {
      mocked.sessionPreview.mockImplementation(async () =>
        sessionPreview({ layers: [previewLayer({ key: "acme-tools", label: "acme-tools", on: false, turnedOff: true, hint: "Preview the session with acme-tools turned on" })] }),
      );

      renderPreview();

      const chip = await layer(/acme-tools/);
      expect(chip).toHaveAttribute("aria-pressed", "false");
      expect(chip).toHaveAttribute("title", "Preview the session with acme-tools turned on");
    });

    it("runs the same include command for a turned-off plugin", async () => {
      mocked.sessionPreview.mockImplementation(async () => sessionPreview({ layers: [previewLayer({ key: "acme-tools", label: "acme-tools", on: false, turnedOff: true })] }));
      renderPreview();

      await userEvent.click(await layer(/acme-tools/));

      expect(mocked.runCommand).toHaveBeenCalledWith("preview:include:acme-tools");
    });

    it("hides Reset Preview while no source is switched", async () => {
      renderPreview();
      await layer(/User/);

      expect(resetPreviewButton()).not.toBeVisible();
    });

    it.each([
      ["a normal source that is left out", previewLayer({ on: false, switched: true })],
      ["a turned-off plugin that is turned on", previewLayer({ key: "acme-tools", label: "acme-tools", on: true, turnedOff: true, switched: true })],
    ])("shows Reset Preview and runs preview:reset with %s", async (_name, switched) => {
      mocked.sessionPreview.mockImplementation(async () => sessionPreview({ layers: [switched] }));
      renderPreview();
      await screen.findByRole("heading", { name: "≈ 18.4k tokens" });

      expect(resetPreviewButton()).toBeVisible();
      await userEvent.click(resetPreviewButton());

      expect(mocked.runCommand).toHaveBeenCalledWith("preview:reset");
    });

    it("shows a toast when the command is refused", async () => {
      mocked.runCommand.mockRejectedValueOnce({ kind: "io", message: "No window", code: null });
      renderPreview();

      await userEvent.click(await layer(/^User/));

      await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not change the session preview: No window" }]));
    });
  });
});
