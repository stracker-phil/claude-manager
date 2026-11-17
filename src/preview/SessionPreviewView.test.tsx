import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList, useList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { CLAUDE_MD_ID, listView } from "../test/listView";
import { previewBlock, previewLayer, sessionPreview } from "../test/overview";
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
const turnAllOn = () => screen.getByText("Turn All On");

beforeEach(() => {
  vi.clearAllMocks();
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
    expect(screen.queryByText(/with sources off/)).not.toBeInTheDocument();
  });

  it("shows the delta while sources are off", async () => {
    mocked.sessionPreview.mockImplementation(async () => sessionPreview({ delta: "−2.4k", change: "≈ 18.4k → 16k" }));

    renderPreview();

    expect(await screen.findByText(/−2\.4k with sources off/)).toBeInTheDocument();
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

    it("shows a file block's import lines with their cost", async () => {
      renderPreview();

      const blocks = await screen.findByRole("list", { name: "Blocks" });
      expect(within(blocks).getByRole("button", { name: /docs\/style\.md/ })).toHaveTextContent("40");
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

  describe("layers", () => {
    it("shows each source as a pressed switch with its amount", async () => {
      renderPreview();

      expect(await layer(/User/)).toHaveAttribute("aria-pressed", "true");
      expect(screen.getByRole("button", { name: /Project/ })).toHaveTextContent("60");
    });

    it("previews the session without a source when its switch is clicked, and with it again on the second click", async () => {
      mocked.sessionPreview.mockImplementation(async (off) => sessionPreview({ total: off.includes("user") ? "≈ 16k" : "≈ 18.4k" }));
      renderPreview();
      const user = await layer(/^User/);

      await userEvent.click(user);
      expect(await screen.findByRole("heading", { name: "≈ 16k tokens" })).toBeInTheDocument();
      expect(mocked.sessionPreview).toHaveBeenLastCalledWith(["user"]);

      await userEvent.click(user);
      expect(await screen.findByRole("heading", { name: "≈ 18.4k tokens" })).toBeInTheDocument();
    });

    it("shows a switched-off source as not pressed", async () => {
      mocked.sessionPreview.mockImplementation(async () => sessionPreview({ layers: [previewLayer({ on: false })] }));

      renderPreview();

      expect(await layer(/User/)).toHaveAttribute("aria-pressed", "false");
    });

    it("shows Turn All On only while a source is off, and it puts every source back", async () => {
      mocked.sessionPreview.mockImplementation(async (off) =>
        sessionPreview({ layers: [previewLayer({ on: !off.includes("user") })] }),
      );
      renderPreview();
      await layer(/User/);
      expect(turnAllOn()).not.toBeVisible();

      await userEvent.click(screen.getByRole("button", { name: /User/ }));
      await vi.waitFor(() => expect(turnAllOn()).toBeVisible());

      await userEvent.click(turnAllOn());
      await vi.waitFor(() => expect(screen.getByRole("button", { name: /User/ })).toHaveAttribute("aria-pressed", "true"));
      expect(turnAllOn()).not.toBeVisible();
    });
  });
});
