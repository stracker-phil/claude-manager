import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ItemDetail, type ListRow } from "../api";
import { MenuHost } from "../components/menu";
import { useMenu } from "../components/menu/state";
import { resetList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { itemDetail, outlineEntry, outlinedBody, paragraph } from "../test/itemDetail";
import { SKILL_ID, listView, row } from "../test/listView";
import { DetailPane } from "./DetailPane";
import { DetailStrip } from "./DetailStrip";
import { resetDetail, useDetail } from "./state";

const mocked = vi.mocked(api, true);

const skill = () => listView().sections[0].rows.find((r) => r.id === SKILL_ID)!;
const outlineButton = () => screen.getByRole("button", { name: "Outline" });
const sourceButton = () => screen.getByRole("button", { name: "Show Source" });
const revealButton = () => screen.getByRole("button", { name: "Reveal in Finder" });
const titled = (title: string) => new RegExp(`${title}$`);

function renderStrip(detail: Partial<ItemDetail> = {}, selected: ListRow = skill()) {
  resetList({ selected: selected.id, selectedRow: selected });
  mocked.itemDetail.mockResolvedValue(itemDetail({ id: selected.id, ...detail }));
  const view = listView({ sections: [{ key: "user", title: null, note: null, count: 1, rows: [selected] }] });
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <DetailStrip view={view} />
      <DetailPane view={view} />
      <MenuHost />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.revealInFinder.mockResolvedValue(undefined);
  resetStore();
  resetList();
  resetDetail();
  useMenu.setState({ menu: null });
});

const realScrollIntoView = Element.prototype.scrollIntoView;
afterEach(() => {
  Element.prototype.scrollIntoView = realScrollIntoView;
});

describe("DetailStrip", () => {
  it("shows no buttons while no row is shown", () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <DetailStrip view={listView()} />
      </QueryClientProvider>,
    );

    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  describe("Outline", () => {
    it("is disabled for an item without headings", async () => {
      renderStrip({ outline: [] });
      await screen.findByRole("heading", { name: "Release Notes" });

      expect(outlineButton()).toBeDisabled();
    });

    it("opens a menu of the headings, each sub-heading moved in by its depth", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      const menu = screen.getByRole("menu", { name: "Outline" });
      expect(menu).toBeInTheDocument();
      expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Overview", "Details", "Usage"]);
      expect(screen.getByRole("menuitem", { name: "Overview" })).not.toHaveStyle({ paddingLeft: "22px" });
      expect(screen.getByRole("menuitem", { name: "Details" })).toHaveStyle({ paddingLeft: "22px" });
    });

    it("indents relative to the shallowest heading", async () => {
      renderStrip({ body: [paragraph("x")], outline: [outlineEntry(2, "a", "Alpha"), outlineEntry(3, "b", "Beta")] });
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      expect(screen.getByRole("menuitem", { name: "Alpha" })).not.toHaveStyle({ paddingLeft: "22px" });
      expect(screen.getByRole("menuitem", { name: "Beta" })).toHaveStyle({ paddingLeft: "22px" });
    });

    it("offers a search field for a long outline only", async () => {
      const many = Array.from({ length: 13 }, (_, i) => outlineEntry(1, `h${i}`, `Heading ${i}`));
      renderStrip({ body: [paragraph("x")], outline: many });
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      expect(screen.getByRole("textbox", { name: "Find a heading" })).toBeInTheDocument();
    });

    it("has no search field for a short outline", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    });

    it("unfolds what hides a chosen heading and scrolls to it", async () => {
      const scrollIntoView = vi.fn();
      Element.prototype.scrollIntoView = scrollIntoView;
      renderStrip(outlinedBody());
      resetDetail({ folded: { [SKILL_ID]: { overview: true } } });
      await waitFor(() => expect(outlineButton()).toBeEnabled());
      expect(screen.queryByRole("heading", { name: titled("Details") })).not.toBeInTheDocument();

      await userEvent.click(outlineButton());
      await userEvent.click(screen.getByRole("menuitem", { name: "Details" }));

      const details = await screen.findByRole("heading", { name: titled("Details") });
      expect(scrollIntoView.mock.contexts).toContain(details);
    });

    it("switches Show Source off so the chosen heading shows", async () => {
      renderStrip({ ...outlinedBody(), source: { text: "# Overview", language: "markdown" } });
      resetDetail({ showSource: true });
      await waitFor(() => expect(outlineButton()).toBeEnabled());
      expect(screen.getByLabelText("Source")).toBeInTheDocument();

      await userEvent.click(outlineButton());
      await userEvent.click(screen.getByRole("menuitem", { name: "Usage" }));

      expect(screen.queryByLabelText("Source")).not.toBeInTheDocument();
      expect(screen.getByRole("heading", { name: titled("Usage") })).toBeInTheDocument();
      expect(sourceButton()).toHaveAttribute("aria-pressed", "false");
    });

    it("opens when the Item menu asks for the Outline of an item with headings", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      act(() => useDetail.getState().requestOutline());

      expect(await screen.findByRole("menu", { name: "Outline" })).toBeInTheDocument();
    });

    it("stays shut when the Item menu asks for the Outline of an item without headings", async () => {
      renderStrip({ outline: [] });
      await screen.findByRole("heading", { name: "Release Notes" });

      act(() => useDetail.getState().requestOutline());

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });

    it("ignores an Outline request made before it mounted", async () => {
      resetDetail({ outlineRequest: 3 });
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });

    it("closes the menu once a heading is chosen", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());
      await userEvent.click(outlineButton());

      await userEvent.click(screen.getByRole("menuitem", { name: "Usage" }));

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(useDetail.getState().scrollRequest?.id).toBe("usage");
    });
  });

  describe("Show Source", () => {
    it("is disabled for an item without a source", async () => {
      renderStrip({ source: null });
      await screen.findByRole("heading", { name: "Release Notes" });

      expect(sourceButton()).toBeDisabled();
    });

    it("shows the raw text when clicked and the rendered body when clicked again", async () => {
      renderStrip({ body: [paragraph("Rendered text.")], source: { text: "Raw text", language: null } });
      await waitFor(() => expect(sourceButton()).toBeEnabled());
      expect(sourceButton()).toHaveAttribute("aria-pressed", "false");

      await userEvent.click(sourceButton());
      expect(sourceButton()).toHaveAttribute("aria-pressed", "true");
      expect(screen.getByLabelText("Source")).toHaveTextContent("Raw text");
      expect(screen.queryByText("Rendered text.")).not.toBeInTheDocument();

      await userEvent.click(sourceButton());
      expect(sourceButton()).toHaveAttribute("aria-pressed", "false");
      expect(screen.getByText("Rendered text.")).toBeInTheDocument();
    });
  });

  describe("Reveal in Finder", () => {
    it("asks Rust to show the selected row in Finder", async () => {
      renderStrip();

      await userEvent.click(revealButton());

      expect(mocked.revealInFinder).toHaveBeenCalledWith(SKILL_ID);
    });

    it("is disabled for a row without a path", () => {
      renderStrip({}, row({ id: "mcp:docs", name: "docs", path: null }));

      expect(revealButton()).toBeDisabled();
    });

    it("shows a toast when Finder can't show the file", async () => {
      mocked.revealInFinder.mockRejectedValue({ kind: "not_found", message: "No such file", field: null });
      renderStrip();

      await userEvent.click(revealButton());

      await waitFor(() => expect(useStore.getState().toasts.map((t) => t.message)).toEqual(["Could not show it in Finder: No such file"]));
    });
  });
});
