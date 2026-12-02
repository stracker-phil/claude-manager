import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList, useList } from "../list/state";
import { resetPreview } from "../preview/state";
import { createQueryClient } from "../queries/queryClient";
import { SKILL_ID, listView, row } from "../test/listView";
import { StatusBar } from "./StatusBar";

const mocked = vi.mocked(api, true);

const USER_GROUP = { kind: "group", key: "user" } as const;
const USER_QUERY = { mode: "sources", group: "user", search: "", everySessionOnly: false, sortByCost: false };

function renderBar() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <StatusBar />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetPreview();
  resetList({ restored: true, sidebar: USER_GROUP });
  mocked.listView.mockResolvedValue(listView());
});

describe("StatusBar", () => {
  describe("the selection summary", () => {
    it("shows the line Rust words for the sidebar's group while no row is shown", async () => {
      mocked.selectionSummary.mockResolvedValue("User · 4 items · ≈ 600 every session");

      renderBar();

      expect(await screen.findByText("User · 4 items · ≈ 600 every session")).toBeInTheDocument();
      expect(mocked.selectionSummary).toHaveBeenCalledWith(USER_QUERY, USER_GROUP, null);
    });

    it("asks about the shown row", async () => {
      mocked.selectionSummary.mockImplementation(async (_query, _sidebar, id) => (id ? "Release Notes · ≈ 90 every session" : "User"));
      useList.getState().select(row({ id: SKILL_ID }));

      renderBar();

      expect(await screen.findByText("Release Notes · ≈ 90 every session")).toBeInTheDocument();
      expect(mocked.selectionSummary).toHaveBeenLastCalledWith(USER_QUERY, USER_GROUP, SKILL_ID);
    });

    it("asks about the group when the selected row is not in the list", async () => {
      useList.getState().select(row({ id: "skill:gone" }));

      renderBar();

      await waitFor(() => expect(mocked.listView).toHaveBeenCalled());
      await waitFor(() => expect(mocked.selectionSummary).toHaveBeenLastCalledWith(USER_QUERY, USER_GROUP, null));
    });

    it("asks for nothing until the saved state has been restored", async () => {
      resetList({ restored: false });

      renderBar();

      await waitFor(() => expect(mocked.statusHints).toHaveBeenCalled());
      expect(mocked.selectionSummary).not.toHaveBeenCalled();
    });
  });

  describe("the key hints", () => {
    it("shows each key as key caps named by its chord, then the label", async () => {
      mocked.statusHints.mockResolvedValue([{ label: "Palette", key: "Mod+Shift+K", command: "page:palette.open" }]);

      renderBar();

      const caps = await screen.findByRole("img", { name: "⇧⌘K" });
      expect(Array.from(caps.querySelectorAll("kbd"), (cap) => cap.textContent)).toEqual(["⇧", "⌘", "K"]);
      expect(screen.getByText("Palette")).toBeInTheDocument();
    });

    it("writes Return as ↩", async () => {
      mocked.statusHints.mockResolvedValue([{ label: "Open", key: "Mod+Enter", command: "page:item.open" }]);

      renderBar();

      expect(await screen.findByRole("img", { name: "⌘↩" })).toBeInTheDocument();
    });

    it("shows the hints in the order Rust sends them", async () => {
      mocked.statusHints.mockResolvedValue([
        { label: "Palette", key: "Mod+K", command: "page:palette.open" },
        { label: "Search", key: "Mod+F", command: "page:search.focus" },
      ]);

      renderBar();

      const palette = await screen.findByText("Palette");
      expect(palette.compareDocumentPosition(screen.getByText("Search")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("shows no hints when the list is empty", async () => {
      renderBar();

      await waitFor(() => expect(mocked.statusHints).toHaveBeenCalled());
      expect(screen.queryByRole("img")).not.toBeInTheDocument();
    });
  });
});
