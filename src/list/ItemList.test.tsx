import { MenuHost, registerPageCommands, useOverlay, type OverlayKind } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render as renderPlain, screen, within, type RenderOptions } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { EDIT_COMMANDS } from "../commands/editCommands";
import { resetDetail, useDetail } from "../detail/state";
import { resetOperations } from "../operations/state";
import { createQueryClient } from "../queries/queryClient";
import { goToItem } from "../test/goTo";
import { itemDetail } from "../test/itemDetail";
import { CLAUDE_MD_ID, FILE_ID, FOLDER_ID, SKILL_ID, filesView, listView, row, section } from "../test/listView";
import { ItemList } from "./ItemList";
import { resetList, useList } from "./state";

const mocked = vi.mocked(api, true);
const option = (name: string) => screen.getByRole("option", { name });

function render(ui: ReactElement, options?: RenderOptions) {
  const client = createQueryClient();
  return renderPlain(ui, { wrapper: ({ children }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>, ...options });
}

function OverlayOpen({ kind }: { kind: OverlayKind }) {
  useOverlay(kind);
  return null;
}

beforeEach(() => {
  vi.clearAllMocks();
  registerPageCommands(EDIT_COMMANDS);
  resetList();
  resetDetail();
  resetOperations();
});

describe("ItemList", () => {
  it("shows each section under a header with its title, count and note", () => {
    render(<ItemList view={listView()} />);

    const user = screen.getByRole("group", { name: "User" });
    expect(user).toHaveTextContent("User");
    expect(user).toHaveTextContent("3");
    expect(user).toHaveTextContent("~/.claude");
    expect(within(user).getByRole("option", { name: "CLAUDE.md" })).toBeInTheDocument();
    expect(within(screen.getByRole("group", { name: "Project" })).getByRole("option", { name: "reviewer" })).toBeInTheDocument();
  });

  it("shows a row's name, muted detail and figure", () => {
    render(<ItemList view={listView()} />);

    expect(option("Release Notes")).toHaveTextContent("release-notes");
    expect(option("Release Notes")).toHaveTextContent("≈ 90");
    expect(option("style")).toHaveTextContent("Shadowed by style (Project)");
  });

  it("shows a cost-sorted list as one flat group without a header", () => {
    const rows = [row({ id: "a", name: "Alpha", figure: "≈ 9" }), row({ id: "b", name: "Beta", figure: "≈ 3" })];

    render(<ItemList view={listView({ sections: [section({ key: "cost", title: null, rows })] })} />);

    const flat = screen.getByRole("group", { name: "Sorted by cost" });
    expect(within(flat).getAllByRole("option").map((o) => o.getAttribute("aria-label"))).toEqual(["Alpha", "Beta"]);
  });

  describe("selecting", () => {
    it("selects a row on click", async () => {
      render(<ItemList view={listView()} />);

      await userEvent.click(option("Release Notes"));

      expect(option("Release Notes")).toHaveAttribute("aria-selected", "true");
      expect(option("CLAUDE.md")).toHaveAttribute("aria-selected", "false");
      expect(useList.getState().selected).toBe(SKILL_ID);
    });

    it("shows what a row costs when used only on the selected row", async () => {
      render(<ItemList view={listView()} />);
      expect(screen.queryByText("+1.2k when used")).not.toBeInTheDocument();

      await userEvent.click(option("Release Notes"));
      expect(screen.getByText("+1.2k when used")).toBeInTheDocument();

      await userEvent.click(option("CLAUDE.md"));
      expect(screen.queryByText("+1.2k when used")).not.toBeInTheDocument();
    });

    it("shows the selected row restored from the saved state as selected", () => {
      resetList({ selected: CLAUDE_MD_ID });

      render(<ItemList view={listView()} />);

      expect(option("CLAUDE.md")).toHaveAttribute("aria-selected", "true");
    });
  });

  describe("highlighting a category", () => {
    const categorized = () =>
      listView({
        sections: [
          section({
            rows: [
              row({ id: "a", name: "Alpha", category: "skills" }),
              row({ id: "b", name: "Beta", category: "contextFiles" }),
              row({ id: "c", name: "Gamma" }),
            ],
          }),
        ],
      });

    it("fades the rows outside the highlighted category, rows without one included", () => {
      resetList({ highlight: "skills" });

      render(<ItemList view={categorized()} />);

      expect(option("Alpha")).not.toHaveClass("list-row--faded");
      expect(option("Beta")).toHaveClass("list-row--faded");
      expect(option("Gamma")).toHaveClass("list-row--faded");
    });

    it("fades nothing without a highlight", () => {
      render(<ItemList view={categorized()} />);

      screen.getAllByRole("option").forEach((o) => expect(o).not.toHaveClass("list-row--faded"));
    });
  });

  describe("folders", () => {
    it("folds the files below a folder when it is clicked and unfolds them on the next click", async () => {
      render(<ItemList view={filesView()} />);
      expect(option("skills")).toHaveAttribute("aria-expanded", "true");

      await userEvent.click(option("skills"));
      expect(option("skills")).toHaveAttribute("aria-expanded", "false");
      expect(screen.queryByRole("option", { name: "notes.md" })).not.toBeInTheDocument();
      expect(option("CLAUDE.md")).toBeInTheDocument();

      await userEvent.click(option("skills"));
      expect(option("notes.md")).toBeInTheDocument();
    });

    it("does not select a folder", async () => {
      render(<ItemList view={filesView()} />);

      await userEvent.click(option("skills"));

      expect(useList.getState().selected).toBeNull();
    });
  });

  describe("right-click", () => {
    const renderWithMenu = (view = listView()) =>
      render(
        <>
          <ItemList view={view} />
          <MenuHost />
        </>,
      );
    const menuItems = () => within(screen.getByRole("menu")).getAllByRole("menuitem").map((item) => item.textContent);

    it("selects the row and opens a menu named after it with the reading actions", () => {
      renderWithMenu();

      fireEvent.contextMenu(option("Release Notes"));

      expect(option("Release Notes")).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("menu", { name: "Release Notes" })).toBeInTheDocument();
      expect(screen.getByRole("menuitemcheckbox", { name: "Show Source" })).toBeInTheDocument();
      expect(menuItems().slice(0, 2)).toEqual(["Reveal in Finder", "Copy Path"]);
    });

    describe("on a shadowed row", () => {
      const winner = () => goToItem({ id: "rule:style-project", places: { sources: "project", types: "rule", files: "project", item: "rule:style-project", file: null } });
      const shadowed = () => row({ id: "rule:style", name: "style", path: "/Users/demo/.claude/rules/style.md", winner: winner() });

      it("offers Go to Winning Item", () => {
        renderWithMenu(listView({ sections: [section({ rows: [shadowed()] })] }));

        fireEvent.contextMenu(option("style"));

        expect(screen.getByRole("menuitem", { name: "Go to Winning Item" })).toBeInTheDocument();
      });

      it("selects the winning item when Go to Winning Item is chosen", async () => {
        resetList({ restored: true, sidebar: { kind: "group", key: "user" } });
        renderWithMenu(listView({ sections: [section({ rows: [shadowed()] })] }));
        fireEvent.contextMenu(option("style"));

        await userEvent.click(screen.getByRole("menuitem", { name: "Go to Winning Item" }));

        expect(useList.getState()).toMatchObject({ selected: "rule:style-project", sidebar: { kind: "group", key: "project" } });
      });

      it("leaves Go to Winning Item out for a row that wins", () => {
        renderWithMenu();

        fireEvent.contextMenu(option("Release Notes"));

        expect(screen.queryByRole("menuitem", { name: "Go to Winning Item" })).not.toBeInTheDocument();
      });
    });

    it("adds the file operations below the reading actions for an item", () => {
      renderWithMenu();

      fireEvent.contextMenu(option("Release Notes"));

      expect(menuItems()).toEqual(["Reveal in Finder", "Copy Path", "Duplicate", "Move…", "Rename…", "Convert to Skill", "Remove…"]);
      expect(screen.getByRole("menuitem", { name: "Convert to Skill" })).toHaveAttribute("aria-disabled", "true");
      expect(screen.getByRole("menuitem", { name: "Remove…" })).toHaveAttribute("aria-disabled", "true");
    });

    it("asks Rust for the Duplicate sheet of the row when Duplicate is chosen", async () => {
      renderWithMenu();
      fireEvent.contextMenu(option("Release Notes"));

      await userEvent.click(screen.getByRole("menuitem", { name: "Duplicate" }));

      expect(mocked.transferForm).toHaveBeenCalledWith("duplicate", SKILL_ID);
    });

    it("offers New File on a folder in Files mode", async () => {
      resetList({ mode: "files" });
      renderWithMenu(filesView());
      fireEvent.contextMenu(option("skills"));

      await userEvent.click(screen.getByRole("menuitem", { name: "New File…" }));

      expect(mocked.newFileForm).toHaveBeenCalledWith(FOLDER_ID);
    });

    it.each([false, true])("checks Show Source in the menu to match Show Source being %s", (showSource) => {
      resetDetail({ showSource });
      renderWithMenu();

      fireEvent.contextMenu(option("Release Notes"));

      expect(screen.getByRole("menuitemcheckbox", { name: "Show Source" })).toHaveAttribute("aria-checked", String(showSource));
    });

    it("switches Show Source when it is chosen", async () => {
      renderWithMenu();
      fireEvent.contextMenu(option("Release Notes"));

      await userEvent.click(screen.getByRole("menuitemcheckbox", { name: "Show Source" }));

      expect(useDetail.getState().showSource).toBe(true);
      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });

    it("asks Rust to reveal the row's file when Reveal in Finder is chosen", async () => {
      renderWithMenu();
      fireEvent.contextMenu(option("Release Notes"));

      await userEvent.click(screen.getByRole("menuitem", { name: "Reveal in Finder" }));

      expect(mocked.revealInFinder).toHaveBeenCalledWith(SKILL_ID);
    });

    it("writes the row's path to the clipboard when Copy Path is chosen", async () => {
      renderWithMenu();
      fireEvent.contextMenu(option("Release Notes"));

      await userEvent.click(screen.getByRole("menuitem", { name: "Copy Path" }));

      expect(navigator.clipboard.writeText).toHaveBeenCalledWith("/Users/demo/.claude/skills/release-notes/SKILL.md");
    });

    it("disables Reveal in Finder and Copy Path for a row without a path", () => {
      const connector = row({ id: "mcp:docs", name: "docs", path: null });
      renderWithMenu(listView({ sections: [section({ rows: [connector] })] }));

      fireEvent.contextMenu(option("docs"));

      expect(screen.getByRole("menuitem", { name: "Reveal in Finder" })).toHaveAttribute("aria-disabled", "true");
      expect(screen.getByRole("menuitem", { name: "Copy Path" })).toHaveAttribute("aria-disabled", "true");
      expect(screen.getByRole("menuitemcheckbox", { name: "Show Source" })).not.toHaveAttribute("aria-disabled");
    });

    it("offers a folder outside Files mode only Reveal in Finder and Copy Path and leaves it unselected", () => {
      const folder = row({ id: FOLDER_ID, path: "/Users/demo/.claude/skills", kind: "folder", icon: "folder", name: "skills" });
      renderWithMenu(listView({ sections: [section({ rows: [folder] })] }));

      fireEvent.contextMenu(option("skills"));

      expect(screen.getByRole("menu", { name: "skills" })).toBeInTheDocument();
      expect(menuItems()).toEqual(["Reveal in Finder", "Copy Path"]);
      expect(screen.queryByRole("menuitemcheckbox")).not.toBeInTheDocument();
      expect(useList.getState().selected).toBeNull();
    });

    it("reveals a folder by its row id", async () => {
      renderWithMenu(filesView());
      fireEvent.contextMenu(option("skills"));

      await userEvent.click(screen.getByRole("menuitem", { name: "Reveal in Finder" }));

      expect(mocked.revealInFinder).toHaveBeenCalledWith(FOLDER_ID);
    });

    it("acts on a right-clicked folder while another row stays selected", async () => {
      resetList({ mode: "files", selected: FILE_ID });
      renderWithMenu(filesView());
      fireEvent.contextMenu(option("skills"));

      await userEvent.click(screen.getByRole("menuitem", { name: "Reveal in Finder" }));

      expect(mocked.revealInFinder).toHaveBeenCalledWith(FOLDER_ID);
      expect(option("notes.md")).toHaveAttribute("aria-selected", "true");
    });

    it("closes on Escape and keeps the row selected", async () => {
      renderWithMenu();
      fireEvent.contextMenu(option("Release Notes"));

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(option("Release Notes")).toHaveAttribute("aria-selected", "true");
    });
  });

  describe("keys", () => {
    it("selects the first row on ArrowDown and the next on the following ArrowDown", async () => {
      render(<ItemList view={listView()} />);

      await userEvent.keyboard("{ArrowDown}");
      expect(option("CLAUDE.md")).toHaveAttribute("aria-selected", "true");

      await userEvent.keyboard("{ArrowDown}");
      expect(option("docs/style.md")).toHaveAttribute("aria-selected", "true");
    });

    it("moves back up on ArrowUp and stops at the first row", async () => {
      resetList({ selected: SKILL_ID });
      render(<ItemList view={listView()} />);

      await userEvent.keyboard("{ArrowUp}{ArrowUp}{ArrowUp}{ArrowUp}");

      expect(option("CLAUDE.md")).toHaveAttribute("aria-selected", "true");
    });

    it("moves past folders without stopping on them", async () => {
      resetList({ selected: FILE_ID });
      render(<ItemList view={filesView()} />);

      await userEvent.keyboard("{ArrowDown}");

      expect(option("CLAUDE.md")).toHaveAttribute("aria-selected", "true");
    });

    it("leaves the arrow keys to a text field", async () => {
      render(
        <>
          <input aria-label="Other" />
          <ItemList view={listView()} />
        </>,
      );

      await userEvent.click(screen.getByRole("textbox", { name: "Other" }));
      await userEvent.keyboard("{ArrowDown}");

      expect(useList.getState().selected).toBeNull();
    });

    it.each<OverlayKind>(["sheet", "popover"])("leaves the arrow keys to an open %s", async (kind) => {
      renderPlain(<OverlayOpen kind={kind} />);
      render(<ItemList view={listView()} />);

      await userEvent.keyboard("{ArrowDown}");

      expect(useList.getState().selected).toBeNull();
    });

    it("selects the row starting with the typed letters while the list has the focus", async () => {
      render(<ItemList view={listView()} />);
      await userEvent.tab();

      await userEvent.keyboard("rev");

      expect(option("reviewer")).toHaveAttribute("aria-selected", "true");
    });

    it.each(["{ArrowDown}", "{ArrowUp}"])("focuses the Items list when %s moves the selection", async (key) => {
      resetList({ selected: SKILL_ID });
      render(<ItemList view={listView()} />);

      await userEvent.keyboard(key);

      expect(screen.getByRole("listbox", { name: "Items" })).toHaveFocus();
    });

    it("selects a row by typed letters without regard to accents", async () => {
      const rows = [row({ id: "a", name: "Alpha" }), row({ id: "b", name: "Café Menu" })];
      render(<ItemList view={listView({ sections: [section({ rows })] })} />);
      await userEvent.tab();

      await userEvent.keyboard("cafe");

      expect(option("Café Menu")).toHaveAttribute("aria-selected", "true");
    });

    it("matches typed letters against the row name, not its detail", async () => {
      const rows = [row({ id: "a", name: "Alpha", detail: "zeta-file" }), row({ id: "b", name: "Beta" })];
      render(<ItemList view={listView({ sections: [section({ rows })] })} />);
      await userEvent.tab();

      await userEvent.keyboard("zeta");

      expect(useList.getState().selected).toBeNull();
    });

    it("selects nothing for typed letters while the list does not have the focus", async () => {
      render(<ItemList view={listView()} />);

      await userEvent.keyboard("rev");

      expect(useList.getState().selected).toBeNull();
    });
  });

  describe("Enter", () => {
    const detailLoaded = async () => {
      await vi.waitFor(() => expect(mocked.itemDetail).toHaveBeenCalledWith(SKILL_ID));
      await act(async () => {});
    };

    it("starts editing the selected row while the list has the focus", async () => {
      resetList({ selected: SKILL_ID });
      render(<ItemList view={listView()} />);
      await userEvent.tab();

      await vi.waitFor(async () => {
        await userEvent.keyboard("{Enter}");
        expect(mocked.itemDraft).toHaveBeenCalledWith(SKILL_ID);
      });
    });

    it("does nothing for a row Rust blocks from editing", async () => {
      mocked.itemDetail.mockResolvedValueOnce(itemDetail({ editBlocked: "Comes with the review-kit plugin; read-only" }));
      resetList({ selected: SKILL_ID });
      render(<ItemList view={listView()} />);
      await userEvent.tab();
      await detailLoaded();

      await userEvent.keyboard("{Enter}");

      expect(mocked.itemDraft).not.toHaveBeenCalled();
    });

    it("does nothing while the focus is elsewhere", async () => {
      resetList({ selected: SKILL_ID });
      render(
        <>
          <button type="button">Other</button>
          <ItemList view={listView()} />
        </>,
      );
      await detailLoaded();
      screen.getByRole("button", { name: "Other" }).focus();

      await userEvent.keyboard("{Enter}");

      expect(mocked.itemDraft).not.toHaveBeenCalled();
    });
  });

  describe("when no row shows", () => {
    it("says why and offers to clear the search", async () => {
      resetList({ search: "zzz" });
      const empty = { text: "No items match “zzz”.", clearSearch: true, clearEverySession: false };
      render(<ItemList view={listView({ sections: [], empty })} />);
      expect(screen.getByText("No items match “zzz”.")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Show All" })).not.toBeInTheDocument();

      await userEvent.click(screen.getByRole("button", { name: "Clear Search" }));

      expect(useList.getState().search).toBe("");
    });

    it("offers to show everything again when Every Session Only hides all", async () => {
      resetList({ everySessionOnly: true });
      const empty = { text: "Nothing loads every session here.", clearSearch: false, clearEverySession: true };
      render(<ItemList view={listView({ sections: [], empty })} />);
      expect(screen.queryByRole("button", { name: "Clear Search" })).not.toBeInTheDocument();

      await userEvent.click(screen.getByRole("button", { name: "Show All" }));

      expect(useList.getState().everySessionOnly).toBe(false);
    });

    it("offers no action when nothing narrows the list", () => {
      const empty = { text: "No items here.", clearSearch: false, clearEverySession: false };

      render(<ItemList view={listView({ sections: [], empty })} />);

      expect(screen.getByText("No items here.")).toBeInTheDocument();
      expect(screen.queryByRole("button")).not.toBeInTheDocument();
    });
  });

  describe("scrolling", () => {
    const renderScrolled = () => {
      let top = 200;
      const { container } = render(<ItemList view={listView()} />);
      Object.assign(container, { scrollTo: ({ top: to }: { top: number }) => (top = to) });
      return () => top;
    };

    it.each([
      ["the mode", () => useList.getState().setMode("files")],
      ["the sidebar group", () => useList.getState().selectSidebar({ kind: "group", key: "user" })],
    ])("goes back to the top when %s changes", (_name, change) => {
      const scrollTop = renderScrolled();

      act(change);

      expect(scrollTop()).toBe(0);
    });

    it("stays where it is when only the search changes", () => {
      const scrollTop = renderScrolled();

      act(() => useList.getState().setSearch("style"));

      expect(scrollTop()).toBe(200);
    });
  });

  it("shows an empty list before the first answer arrives", () => {
    render(<ItemList view={undefined} />);

    expect(screen.getByRole("listbox", { name: "Items" })).toBeEmptyDOMElement();
  });
});
