import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ListView, type MenuShortcut } from "../api";
import { OPERATION_COMMANDS } from "../commands/operationCommands";
import { clearCommands, registerCommands } from "../commands/registry";
import { resetOperations } from "../operations/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { FILE_ID, listView, row } from "../test/listView";
import { ListStrip } from "./ListStrip";
import { resetList, useList } from "./state";

const mocked = vi.mocked(api, true);
const searchField = () => screen.getByRole("searchbox", { name: "Search" });
const searchButton = () => screen.getByRole("button", { name: "Search" });
const shortcut = (command: string, key: string): MenuShortcut => ({ menu: "List", label: command, command, defaultKey: key, key });

const renderStrip = (view?: ListView) =>
  render(
    <QueryClientProvider client={createQueryClient()}>
      <ListStrip view={view} />
    </QueryClientProvider>,
  );

beforeEach(() => {
  vi.clearAllMocks();
  mocked.menuShortcuts.mockResolvedValue([]);
  clearCommands();
  registerCommands(OPERATION_COMMANDS);
  resetStore();
  resetOperations();
  resetList();
});

describe("ListStrip", () => {
  it("shows the selection's title and subtitle", () => {
    renderStrip(listView({ title: "Skills", subtitle: "12 items" }));

    expect(screen.getByText("Skills")).toBeInTheDocument();
    expect(screen.getByText("12 items")).toBeInTheDocument();
  });

  describe("search", () => {
    it("keeps the field hidden until the Search button opens it", async () => {
      renderStrip(listView());
      expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
      expect(searchButton()).toHaveAttribute("aria-pressed", "false");

      await userEvent.click(searchButton());

      expect(searchField()).toHaveFocus();
      expect(searchButton()).toHaveAttribute("aria-pressed", "true");
      expect(screen.queryByText("All Items")).not.toBeInTheDocument();
    });

    it("shows what is typed in the field", async () => {
      renderStrip();
      await userEvent.click(searchButton());

      await userEvent.type(searchField(), "style");

      expect(searchField()).toHaveValue("style");
      expect(useList.getState().search).toBe("style");
    });

    it("clears the search, closes the field and brings the titles back on Escape", async () => {
      resetList({ search: "style" });
      renderStrip(listView());
      expect(searchField()).toHaveValue("style");

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
      expect(screen.getByText("All Items")).toBeInTheDocument();
      expect(useList.getState().search).toBe("");
    });

    it("closes and clears on the next click of the Search button", async () => {
      renderStrip(listView());
      await userEvent.click(searchButton());
      await userEvent.type(searchField(), "style");

      await userEvent.click(searchButton());

      expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
      expect(searchButton()).toHaveAttribute("aria-pressed", "false");
      expect(useList.getState().search).toBe("");
    });

    it("opens and takes the focus when the search is asked for", () => {
      renderStrip();

      act(() => useList.getState().focusSearch());

      expect(searchField()).toHaveFocus();
    });

    it("closes an empty field when the focus leaves it", async () => {
      renderStrip();
      await userEvent.click(searchButton());

      await userEvent.click(document.body);

      expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
    });

    it("keeps a field with text open when the focus leaves it", async () => {
      renderStrip();
      await userEvent.click(searchButton());
      await userEvent.type(searchField(), "style");

      await userEvent.click(document.body);

      expect(searchField()).toHaveValue("style");
    });
  });

  describe("New button", () => {
    it("starts the New Item form outside Files mode", async () => {
      renderStrip();

      await userEvent.click(screen.getByRole("button", { name: "New Item…" }));

      expect(mocked.newItemForm).toHaveBeenCalled();
    });

    it("is off in Files mode without a selected file", () => {
      resetList({ mode: "files" });

      renderStrip();

      expect(screen.getByRole("button", { name: "New File…" })).toBeDisabled();
      expect(screen.queryByRole("button", { name: "New Item…" })).not.toBeInTheDocument();
    });

    it("starts the New File form for the selected file in Files mode", async () => {
      const file = row({ id: FILE_ID, path: "/Users/demo/.claude/skills/notes.md", kind: "file", icon: "file", newFile: true });
      resetList({ mode: "files", selected: FILE_ID, selectedRow: file });
      renderStrip();

      await userEvent.click(screen.getByRole("button", { name: "New File…" }));

      expect(mocked.newFileForm).toHaveBeenCalledWith(FILE_ID);
    });
  });

  describe("toggles", () => {
    it.each(["Every Session Only", "Sort by Cost"])("switches %s on and off", async (label) => {
      renderStrip();
      expect(screen.getByRole("button", { name: label })).toHaveAttribute("aria-pressed", "false");

      await userEvent.click(screen.getByRole("button", { name: label }));
      expect(screen.getByRole("button", { name: label })).toHaveAttribute("aria-pressed", "true");

      await userEvent.click(screen.getByRole("button", { name: label }));
      expect(screen.getByRole("button", { name: label })).toHaveAttribute("aria-pressed", "false");
    });

    it("shows a restored toggle as on", () => {
      resetList({ sortByCost: true });

      renderStrip();

      expect(screen.getByRole("button", { name: "Sort by Cost" })).toHaveAttribute("aria-pressed", "true");
      expect(screen.getByRole("button", { name: "Every Session Only" })).toHaveAttribute("aria-pressed", "false");
    });
  });

  describe("tooltips", () => {
    it("name each button and end with its key once known", async () => {
      mocked.menuShortcuts.mockResolvedValue([
        shortcut("page:list.search", "Mod+F"),
        shortcut("page:list.sortByCost", "Mod+J"),
        shortcut("page:item.new", "Mod+N"),
      ]);

      renderStrip();

      await waitFor(() => expect(searchButton()).toHaveAttribute("title", "Search this list (⌘F)"));
      expect(screen.getByRole("button", { name: "Sort by Cost" })).toHaveAttribute("title", "Sort by Cost (⌘J)");
      expect(screen.getByRole("button", { name: "New Item…" })).toHaveAttribute("title", "Create a skill, agent, rule or other item (⌘N)");
      expect(screen.getByRole("button", { name: "Every Session Only" })).toHaveAttribute("title", "Every Session Only");
    });
  });
});
