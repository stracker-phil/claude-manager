import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList, useList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { DEMO_PROFILE, DEMO_PROJECT, environment } from "../test/environment";
import { glossaryEntry } from "../test/goTo";
import { CLAUDE_MD_ID, filesView, listView } from "../test/listView";
import { CLAUDE_MD_LINK, HIDDEN_LINK, costRow, insight, overview } from "../test/overview";
import { OverviewView } from "./OverviewView";

const mocked = vi.mocked(api, true);

function renderOverview(view = listView()) {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <OverviewView view={view} />
    </QueryClientProvider>,
  );
}

const worthALook = () => screen.findByRole("region", { name: "Worth a look" });

beforeEach(() => {
  vi.clearAllMocks();
  mocked.getOverview.mockResolvedValue(overview());
  mocked.getEnvironment.mockResolvedValue(environment());
  resetList();
});

describe("OverviewView", () => {
  it("renders nothing before the overview is read", () => {
    mocked.getOverview.mockReturnValue(new Promise(() => {}));

    const { container } = renderOverview();

    expect(container).toBeEmptyDOMElement();
  });

  describe("the head and tiles", () => {
    it("names the project and shows where the environment comes from", async () => {
      renderOverview();

      expect(await screen.findByRole("heading", { name: "Environment" })).toBeInTheDocument();
      expect(screen.getByText(DEMO_PROJECT.name)).toBeInTheDocument();
      expect(screen.getByText(`${DEMO_PROFILE.displayPath} · ${DEMO_PROJECT.displayPath}`)).toBeInTheDocument();
    });

    it("explains the tiles and the window shares with the glossary", async () => {
      mocked.glossary.mockResolvedValue([
        glossaryEntry("every-session", "Loads at the start of every session."),
        glossaryEntry("when-used", "Loads only when Claude uses the item."),
        glossaryEntry("context-window", "How much one session can hold."),
      ]);

      renderOverview();

      await vi.waitFor(() => expect(screen.getByText("Every session", { selector: "dt" })).toHaveAttribute("title", "Loads at the start of every session."));
      expect(screen.getByText("When used", { selector: "dt" })).toHaveAttribute("title", "Loads only when Claude uses the item.");
      expect(screen.getByText(/200k window/)).toHaveAttribute("title", "How much one session can hold.");
    });

    it("names the profile when no project is chosen", async () => {
      mocked.getEnvironment.mockResolvedValue(environment({ project: null }));

      renderOverview();

      expect(await screen.findByRole("heading", { name: "Environment" })).toBeInTheDocument();
      expect(screen.getByText(DEMO_PROFILE.name)).toBeInTheDocument();
      expect(screen.queryByText(DEMO_PROJECT.name)).not.toBeInTheDocument();
      expect(screen.getByText(DEMO_PROFILE.displayPath)).toBeInTheDocument();
    });

    it("titles the page Environment and shows its lead", async () => {
      renderOverview();

      expect(await screen.findByRole("article", { name: "Environment" })).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Environment" })).toBeInTheDocument();
      expect(screen.getByText("What every new session starts with")).toBeInTheDocument();
    });

    it("shows the every-session, when-used and item totals without the model", async () => {
      renderOverview();

      expect(await screen.findByText("Every session", { selector: "dt" })).toBeInTheDocument();
      expect(screen.getByText("≈ 18.4k", { selector: "dd" })).toBeInTheDocument();
      expect(screen.getByText("+5.2k", { selector: "dd" })).toBeInTheDocument();
      expect(screen.getByText("Items", { selector: "dt" }).nextElementSibling).toHaveTextContent("12");
      expect(screen.queryByText("Model", { selector: "dt" })).not.toBeInTheDocument();
      expect(screen.queryByText("opus")).not.toBeInTheDocument();
    });

    it("ends with the footnote that the figures are estimates", async () => {
      renderOverview();

      expect(await screen.findByText("Every figure is an estimate.")).toBeInTheDocument();
    });

    it("shows each context window's share", async () => {
      renderOverview();

      const windows = await screen.findByRole("list", { name: "Context windows" });
      expect(within(windows).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["200k window9%", "1M window2%"]);
    });
  });

  describe("the cost tables", () => {
    it("lists the rows by source and by type in their own tables", async () => {
      mocked.getOverview.mockResolvedValue(
        overview({
          bySource: [costRow({ label: "Claude Code core", icon: null, key: null, items: "—", everySession: "16k", whenUsed: "—" }), costRow()],
          byType: [costRow({ label: "Skills", icon: "skill", mode: "types", key: "skill", items: "3" })],
        }),
      );

      renderOverview();

      const bySource = await screen.findByRole("region", { name: "By source" });
      expect(within(bySource).getByRole("rowheader", { name: "Claude Code core" })).toBeInTheDocument();
      expect(within(bySource).getByRole("row", { name: /^User\s*4\s*1\.2k\s*300$/ })).toBeInTheDocument();
      const byType = screen.getByRole("region", { name: "By type" });
      expect(within(byType).getByRole("rowheader", { name: "Skills" })).toBeInTheDocument();
      expect(within(byType).queryByRole("rowheader", { name: "User" })).not.toBeInTheDocument();
    });

    it("shows the group of a clicked row in the sidebar", async () => {
      mocked.getOverview.mockResolvedValue(overview({ byType: [costRow({ label: "Skills", icon: "skill", mode: "types", key: "skill" })] }));
      renderOverview();

      await userEvent.click(await screen.findByRole("button", { name: "Skills" }));

      expect(useList.getState()).toMatchObject({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: null });
    });
  });

  describe("worth a look", () => {
    it("says nothing stands out when there are no insights", async () => {
      mocked.getOverview.mockResolvedValue(overview({ insights: [] }));

      renderOverview();

      expect(await screen.findByText("Nothing stands out.")).toBeInTheDocument();
    });

    it("lists each insight's text with the rows it is about", async () => {
      mocked.getOverview.mockResolvedValue(
        overview({
          insights: [
            insight({ key: "problem:a", kind: "problem", tone: "attention", text: "Invalid YAML in the release skill.", links: [CLAUDE_MD_LINK] }),
            insight({ key: "descriptions", kind: "descriptions", tone: "fine", text: "Skill descriptions are fine." }),
          ],
        }),
      );

      renderOverview();

      const section = await worthALook();
      expect(within(section).getByText("Invalid YAML in the release skill.")).toBeInTheDocument();
      expect(within(section).getByText("Skill descriptions are fine.")).toBeInTheDocument();
      expect(within(section).getAllByRole("button")).toHaveLength(1);
      expect(within(section).queryByText("Nothing stands out.")).not.toBeInTheDocument();
    });

    it("selects the row of a clicked link", async () => {
      renderOverview();

      await userEvent.click(within(await worthALook()).getByRole("button", { name: /CLAUDE\.md/ }));

      expect(useList.getState().selected).toBe(CLAUDE_MD_ID);
    });

    it("disables a link whose row the list does not show", async () => {
      mocked.getOverview.mockResolvedValue(overview({ insights: [insight({ links: [HIDDEN_LINK] })] }));

      renderOverview();

      expect(within(await worthALook()).getByRole("button", { name: /Archived Rule/ })).toBeDisabled();
    });

    it("follows the file row in Files mode", async () => {
      resetList({ mode: "files" });

      renderOverview(filesView());

      await userEvent.click(within(await worthALook()).getByRole("button", { name: /CLAUDE\.md/ }));
      expect(useList.getState().selected).toBe("file:/Users/demo/.claude/CLAUDE.md");
    });

    it("disables a link while the list shows no rows", async () => {
      renderOverview(listView({ sections: [] }));

      expect(within(await worthALook()).getByRole("button", { name: /CLAUDE\.md/ })).toBeDisabled();
    });
  });

  describe("the breakdown", () => {
    const breakdown = () => screen.findByRole("region", { name: "Breakdown" });

    it("lists each category with its share and amount, items folded", async () => {
      renderOverview();

      const section = await breakdown();
      expect(within(section).getByRole("button", { name: /Claude Code/ })).toHaveTextContent("87%16k");
      expect(within(section).getByRole("button", { name: /Context files/ })).toHaveAttribute("aria-expanded", "false");
      expect(within(section).queryByRole("button", { name: /Archived Rule/ })).not.toBeInTheDocument();
    });

    it("unfolds a category into its items and folds it again on the next click", async () => {
      renderOverview();
      const section = await breakdown();
      const category = within(section).getByRole("button", { name: /Context files/ });

      await userEvent.click(category);
      expect(category).toHaveAttribute("aria-expanded", "true");
      expect(within(section).getByRole("button", { name: /CLAUDE\.md/ })).toHaveTextContent("≈ 420");
      expect(within(section).getByRole("button", { name: /Archived Rule/ })).toBeDisabled();

      await userEvent.click(category);
      expect(category).toHaveAttribute("aria-expanded", "false");
      expect(within(section).queryByRole("button", { name: /CLAUDE\.md/ })).not.toBeInTheDocument();
    });

    it("leaves a category without items unfoldable and explains it in a tooltip", async () => {
      renderOverview();

      const core = within(await breakdown()).getByRole("button", { name: /Claude Code/ });
      await userEvent.click(core);

      expect(core).not.toHaveAttribute("aria-expanded");
      expect(core).toHaveAttribute("title", expect.stringContaining("system prompt"));
    });
  });
});
