import { registerPageCommands, setMenuKeys, withKey } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ListView } from "../api";
import { OPERATION_COMMANDS } from "../commands/operationCommands";
import { resetOperations } from "../operations/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { FILE_ID, listView, row } from "../test/listView";
import { ListStrip } from "./ListStrip";
import { resetList, useList } from "./state";

const mocked = vi.mocked(api, true);
const searchField = () => screen.getByRole("searchbox", { name: "Search" });
const searchButton = () => screen.getByRole("button", { name: "Search" });
const tooltip = (el: HTMLElement) => withKey(el.getAttribute("title") ?? "", el.getAttribute("data-command") ?? "");

const renderStrip = (view?: ListView) =>
  render(
    <QueryClientProvider client={createQueryClient()}>
      <ListStrip view={view} />
    </QueryClientProvider>,
  );

beforeEach(() => {
  vi.clearAllMocks();
  registerPageCommands(OPERATION_COMMANDS);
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

    it("clears the search, closes the field and brings the titles back on one Escape, even with text in it", async () => {
      resetList({ search: "style" });
      renderStrip(listView());
      expect(searchField()).toHaveValue("style");

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
      expect(screen.getByText("All Items")).toBeInTheDocument();
      expect(useList.getState().search).toBe("");
    });

    it("closes an empty field on Escape", async () => {
      renderStrip(listView());
      await userEvent.click(searchButton());

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
    });

    it.each([
      ["is flagged as composing", { isComposing: true }],
      ["carries WebKit's key code 229", { keyCode: 229 }],
    ])("keeps the field and its text on an Escape that ends a composition and %s", (_case, composition) => {
      resetList({ search: "style" });
      renderStrip(listView());

      fireEvent.keyDown(searchField(), { key: "Escape", ...composition });

      expect(searchField()).toHaveValue("style");
      expect(useList.getState().search).toBe("style");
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
    it.each([
      ["Search", "Search this list", "page:list.search"],
      ["Every Session Only", "Every Session Only", "page:list.everySessionOnly"],
      ["Sort by Cost", "Sort by Cost", "page:list.sortByCost"],
      ["New Item…", "Create a skill, agent, rule or other item", "page:item.new"],
    ])("name the %s button plainly and its menu command", (name, title, command) => {
      renderStrip();

      expect(screen.getByRole("button", { name })).toHaveAttribute("title", title);
      expect(screen.getByRole("button", { name })).toHaveAttribute("data-command", command);
    });

    it("name the New File button and its menu command in Files mode", () => {
      resetList({ mode: "files" });

      renderStrip();

      expect(screen.getByRole("button", { name: "New File…" })).toHaveAttribute("title", "Create a file in the selected file's folder");
      expect(screen.getByRole("button", { name: "New File…" })).toHaveAttribute("data-command", "page:file.new");
    });

    it("end with the menu's key once known", () => {
      renderStrip();
      act(() => setMenuKeys({ "page:list.search": "Mod+F", "page:list.sortByCost": "Mod+J" }));

      expect(tooltip(searchButton())).toBe("Search this list (⌘F)");
      expect(tooltip(screen.getByRole("button", { name: "Sort by Cost" }))).toBe("Sort by Cost (⌘J)");
      expect(tooltip(screen.getByRole("button", { name: "Every Session Only" }))).toBe("Every Session Only");
    });
  });
});
