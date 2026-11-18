import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList, useList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { useSessions } from "../sessions/state";
import { glossaryEntry } from "../test/goTo";
import { overview } from "../test/overview";
import { SESSION_ID, sessionDetail } from "../test/sessions";
import { CostSummary } from "./CostSummary";

const mocked = vi.mocked(api, true);
const legendRow = async (name: RegExp) => within(await screen.findByRole("list")).getByRole("button", { name });
const legend = (name: RegExp) => within(screen.getByRole("list")).getByRole("button", { name });
const center = () => screen.getByRole("button", { name: "Show everything a session starts with" });
const fadedArcs =(container: HTMLElement) => container.querySelectorAll(".donut__arc--faded").length;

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
  mocked.sessionDetail.mockImplementation(async (id: string) => sessionDetail({ id }));
  resetList();
  useSessions.setState({ session: null });
});

describe("CostSummary", () => {
  it("shows a legend row with label and amount for each donut segment and the context share in the ring", async () => {
    const { container } = renderSummary();

    expect(await legendRow(/Claude Code/)).toHaveTextContent("16k");
    expect(legend(/Context files/)).toHaveTextContent("2.4k");
    expect(container.querySelectorAll(".donut__arc")).toHaveLength(2);
    expect(center()).toHaveTextContent("9.2%");
    expect(center()).toHaveTextContent("before you type");
  });

  it("shows the one bar for the window a session gets, with its label and used share", async () => {
    renderSummary();

    expect(await screen.findByText("200k context")).toBeInTheDocument();
    expect(screen.getByText("9.2% used")).toBeInTheDocument();
    expect(screen.queryByText("1M context")).not.toBeInTheDocument();
  });

  it("carries the glossary entry and the window note in the bar label's tooltip", async () => {
    mocked.glossary.mockResolvedValue([glossaryEntry("context-window", "The room a session has for its context.")]);
    renderSummary();

    const label = await screen.findByText("200k context");

    await vi.waitFor(() => expect(label.title).toMatch(/^The room a session has for its context\.\n/));
    expect(label.title).toContain("Assumed 200k: no recent session shows the window.");
  });

  it("shows the model line", async () => {
    renderSummary();

    expect(await screen.findByText("Model: claude-opus-5-5 · last session")).toBeInTheDocument();
  });

  it("names the group Context usage", async () => {
    renderSummary();

    expect(await screen.findByRole("group", { name: "Context usage" })).toBeInTheDocument();
  });

  it("explains the question mark with the context-used glossary entry", async () => {
    mocked.glossary.mockResolvedValue([glossaryEntry("context-used", "How much of the window a new session fills.")]);
    renderSummary();

    expect(await screen.findByTitle("How much of the window a new session fills.")).toBeInTheDocument();
  });

  it("opens the Sessions page on the Preview when the center is clicked", async () => {
    renderSummary();
    await legendRow(/Claude Code/);

    await userEvent.click(center());

    expect(useList.getState().sidebar).toEqual({ kind: "sessionPreview" });
    expect(useSessions.getState().session).toBeNull();
  });

  describe("on the Sessions page", () => {
    beforeEach(() => {
      resetList({ sidebar: { kind: "sessionPreview" } });
    });

    it("shows the donut, legend, bar and model line of the selected past session", async () => {
      useSessions.setState({ session: SESSION_ID });

      renderSummary();

      expect(await screen.findByText("Model: claude-opus-5-5 · this session")).toBeInTheDocument();
      expect(legend(/Claude Code/)).toHaveTextContent("14k");
      expect(legend(/Context files/)).toHaveTextContent("1.9k");
      expect(center()).toHaveTextContent("7.9%");
      expect(center()).toHaveTextContent("at session start");
      expect(screen.getByText("7.9% used")).toBeInTheDocument();
      expect(screen.queryByText("Model: claude-opus-5-5 · last session")).not.toBeInTheDocument();
    });

    it("shows the environment's figures while the Preview is selected", async () => {
      renderSummary();

      expect(await legendRow(/Claude Code/)).toHaveTextContent("16k");
      expect(center()).toHaveTextContent("9.2%");
      expect(mocked.sessionDetail).not.toHaveBeenCalled();
    });

    it("keeps the environment's figures until the selected session has been read", async () => {
      mocked.sessionDetail.mockReturnValue(new Promise(() => {}));
      useSessions.setState({ session: SESSION_ID });

      renderSummary();

      expect(await legendRow(/Claude Code/)).toHaveTextContent("16k");
    });

    it("returns to the Preview and keeps the Sessions page when the center is clicked", async () => {
      useSessions.setState({ session: SESSION_ID });
      renderSummary();
      await screen.findByText("Model: claude-opus-5-5 · this session");

      await userEvent.click(center());

      expect(useSessions.getState().session).toBeNull();
      expect(useList.getState().sidebar).toEqual({ kind: "sessionPreview" });
      expect(await screen.findByText("Model: claude-opus-5-5 · last session")).toBeInTheDocument();
    });
  });

  it("shows the environment's figures on another page even while a session is selected", async () => {
    resetList({ sidebar: { kind: "environment" } });
    useSessions.setState({ session: SESSION_ID });

    renderSummary();

    expect(await legendRow(/Claude Code/)).toHaveTextContent("16k");
    expect(mocked.sessionDetail).not.toHaveBeenCalled();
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
      expect(legend(/Claude Code/)).toHaveAttribute("aria-pressed", "false");
      expect(useList.getState().highlight).toBe("contextFiles");

      await userEvent.click(row);
      expect(row).toHaveAttribute("aria-pressed", "false");
      expect(useList.getState().highlight).toBeNull();
    });

    it("switches the highlight to another category when its row is clicked", async () => {
      renderSummary();
      await userEvent.click(await legendRow(/Context files/));

      await userEvent.click(legend(/Claude Code/));

      expect(useList.getState().highlight).toBe("core");
    });

    it("highlights the category of a clicked arc", async () => {
      const { container } = renderSummary();
      await legendRow(/Claude Code/);

      await userEvent.click(container.querySelectorAll(".donut__arc")[1]);

      expect(useList.getState().highlight).toBe("contextFiles");
      expect(legend(/Context files/)).toHaveAttribute("aria-pressed", "true");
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

    it("names the hovered category's amount and label in the center and restores the share on leaving", async () => {
      renderSummary();
      const row = await legendRow(/Context files/);

      await userEvent.hover(row);
      expect(center()).toHaveTextContent("2.4k");
      expect(center()).toHaveTextContent("Context files");
      expect(center()).not.toHaveTextContent("9.2%");

      await userEvent.unhover(row);
      expect(center()).toHaveTextContent("9.2%");
      expect(center()).toHaveTextContent("before you type");
    });

    it("keeps the center button's name while a category is hovered and reads the value from its description", async () => {
      renderSummary();
      const row = await legendRow(/Context files/);
      expect(center()).toHaveAccessibleDescription("9.2% before you type");

      await userEvent.hover(row);

      expect(center()).toHaveAccessibleName("Show everything a session starts with");
      expect(center()).toHaveAccessibleDescription("2.4k Context files");
    });

    it("keeps naming the highlighted category in the center", async () => {
      renderSummary();

      await userEvent.click(await legendRow(/Claude Code/));
      await userEvent.unhover(legend(/Claude Code/));

      expect(center()).toHaveTextContent("16k");
      expect(center()).toHaveTextContent("Claude Code");
    });

    it("marks the legend row of a hovered arc", async () => {
      const { container } = renderSummary();
      await legendRow(/Claude Code/);

      await userEvent.hover(container.querySelectorAll(".donut__arc")[1]);

      expect(legend(/Context files/)).toHaveClass("cost-legend__row--hovered");
      expect(legend(/Claude Code/)).not.toHaveClass("cost-legend__row--hovered");
    });

    it("keeps the other arcs faded while a category is highlighted", async () => {
      const { container } = renderSummary();
      await userEvent.click(await legendRow(/Context files/));

      expect(fadedArcs(container)).toBe(1);
      expect(container.querySelectorAll(".donut__arc")[0]).toHaveClass("donut__arc--faded");
    });
  });
});
