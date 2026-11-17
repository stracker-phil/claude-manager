import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList, useList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { glossaryEntry } from "../test/goTo";
import { overview } from "../test/overview";
import { CostSummary } from "./CostSummary";

const mocked = vi.mocked(api, true);
const legendRow = (name: RegExp) => screen.findByRole("button", { name });
const fadedArcs = (container: HTMLElement) => container.querySelectorAll(".donut__arc--faded").length;

function renderSummary() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <CostSummary />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.getOverview.mockResolvedValue(overview());
  resetList();
});

describe("CostSummary", () => {
  it("shows a legend row with label and amount for each donut segment and the total in the ring", async () => {
    const { container } = renderSummary();

    expect(await legendRow(/Claude Code/)).toHaveTextContent("16k");
    expect(screen.getByRole("button", { name: /Context files/ })).toHaveTextContent("2.4k");
    expect(container.querySelectorAll(".donut__arc")).toHaveLength(2);
    expect(screen.getByRole("group", { name: "Cost by category" })).toHaveTextContent("≈ 18.4k");
  });

  it("renders nothing while the overview is unread or has no segments", async () => {
    mocked.getOverview.mockResolvedValue(overview({ donut: [] }));

    const { container } = renderSummary();

    await vi.waitFor(() => expect(mocked.getOverview).toHaveBeenCalled());
    expect(container).toBeEmptyDOMElement();
  });

  describe("tooltips", () => {
    it("explains the Claude Code row with the glossary before its share", async () => {
      mocked.glossary.mockResolvedValue([glossaryEntry("core", "What Claude Code itself loads.")]);
      renderSummary();

      const core = await legendRow(/Claude Code/);

      await vi.waitFor(() => expect(core.title).toMatch(/^What Claude Code itself loads\.\n/));
      expect(core.title).toContain("of every session");
    });

    it("gives the other rows their share only", async () => {
      mocked.glossary.mockResolvedValue([glossaryEntry("core", "What Claude Code itself loads.")]);
      renderSummary();

      const row = await legendRow(/Context files/);

      expect(row.title).toMatch(/^\d+% of every session/);
    });
  });

  describe("highlighting", () => {
    it("presses the legend row and highlights its category in the list on click, and ends it on the second click", async () => {
      renderSummary();
      const row = await legendRow(/Context files/);

      await userEvent.click(row);
      expect(row).toHaveAttribute("aria-pressed", "true");
      expect(screen.getByRole("button", { name: /Claude Code/ })).toHaveAttribute("aria-pressed", "false");
      expect(useList.getState().highlight).toBe("contextFiles");

      await userEvent.click(row);
      expect(row).toHaveAttribute("aria-pressed", "false");
      expect(useList.getState().highlight).toBeNull();
    });

    it("switches the highlight to another category when its row is clicked", async () => {
      renderSummary();
      await userEvent.click(await legendRow(/Context files/));

      await userEvent.click(screen.getByRole("button", { name: /Claude Code/ }));

      expect(useList.getState().highlight).toBe("core");
    });

    it("highlights the category of a clicked arc", async () => {
      const { container } = renderSummary();
      await legendRow(/Claude Code/);

      await userEvent.click(container.querySelectorAll(".donut__arc")[1]);

      expect(useList.getState().highlight).toBe("contextFiles");
      expect(screen.getByRole("button", { name: /Context files/ })).toHaveAttribute("aria-pressed", "true");
    });
  });

  describe("hovering", () => {
    it("fades the other arcs while a legend row is hovered and restores them on leaving", async () => {
      const { container } = renderSummary();
      const row = await legendRow(/Claude Code/);
      expect(fadedArcs(container)).toBe(0);

      await userEvent.hover(row);
      expect(fadedArcs(container)).toBe(1);
      expect(container.querySelectorAll(".donut__arc")[0]).not.toHaveClass("donut__arc--faded");

      await userEvent.unhover(row);
      expect(fadedArcs(container)).toBe(0);
    });

    it("marks the legend row of a hovered arc", async () => {
      const { container } = renderSummary();
      await legendRow(/Claude Code/);

      await userEvent.hover(container.querySelectorAll(".donut__arc")[1]);

      expect(screen.getByRole("button", { name: /Context files/ })).toHaveClass("cost-legend__row--hovered");
      expect(screen.getByRole("button", { name: /Claude Code/ })).not.toHaveClass("cost-legend__row--hovered");
    });

    it("keeps the other arcs faded while a category is highlighted", async () => {
      const { container } = renderSummary();
      await userEvent.click(await legendRow(/Context files/));

      expect(fadedArcs(container)).toBe(1);
      expect(container.querySelectorAll(".donut__arc")[0]).toHaveClass("donut__arc--faded");
    });
  });
});
