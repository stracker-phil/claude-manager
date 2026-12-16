import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { MenuHost } from "@burrow/ui";
import { api, type ListView } from "../api";
import { resetList, useList } from "../list/state";
import { applyRemoval, useRemoval } from "../operations/removal";
import { createQueryClient } from "../queries/queryClient";
import { glossaryEntry } from "../test/goTo";
import { listView } from "../test/listView";
import { Sidebar } from "./Sidebar";

const mocked = vi.mocked(api, true);
const group = (label: string) => screen.getByRole("button", { name: new RegExp(`^${label}`) });

const renderSidebar = (view: ListView | null = listView()) =>
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Sidebar view={view ?? undefined} />
    </QueryClientProvider>,
  );

beforeEach(() => {
  vi.clearAllMocks();
  resetList();
});

describe("Sidebar", () => {
  it("lists the mode's groups with their counts", () => {
    renderSidebar();

    expect(group("User")).toHaveTextContent("4");
    expect(group("Project")).toHaveTextContent("1");
    expect(group("acme-tools")).toHaveTextContent("2");
  });

  describe("All Items", () => {
    it("is the first row of the groups, with the count of everything", () => {
      renderSidebar();

      const names = screen.getAllByRole("button").map((button) => button.textContent);
      const all = names.indexOf("All Items5");
      expect(names.slice(all, all + 2)).toEqual(["All Items5", "User4"]);
      expect(names.slice(0, all)).not.toContain("User4");
      expect(group("All Items")).toHaveTextContent("5");
    });

    it("is called All Locations in Files mode", () => {
      resetList({ mode: "files" });
      renderSidebar(listView({ all: { ...listView().all, label: "All Locations" } }));

      expect(group("All Locations")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /^All Items/ })).not.toBeInTheDocument();
    });

    it("is the current row at first", () => {
      renderSidebar();

      expect(group("All Items")).toHaveAttribute("aria-current", "true");
      expect(group("Environment")).not.toHaveAttribute("aria-current");
    });

    it("is left out before the list has arrived", () => {
      renderSidebar(null);

      expect(screen.queryByRole("button", { name: /^All Items/ })).not.toBeInTheDocument();
    });

    it("becomes the current row on click and keeps the selected item", async () => {
      resetList({ sidebar: { kind: "group", key: "user" }, selected: "claude-md:user" });
      renderSidebar();

      await userEvent.click(group("All Items"));

      expect(group("All Items")).toHaveAttribute("aria-current", "true");
      expect(group("User")).not.toHaveAttribute("aria-current");
      expect(useList.getState().sidebar).toEqual({ kind: "all" });
      expect(useList.getState().selected).toBe("claude-md:user");
    });
  });

  it("puts the plugin groups under a Plugins caption", () => {
    renderSidebar();

    const plugins = screen.getByRole("group", { name: "Plugins" });
    expect(plugins).toHaveTextContent("Plugins");
    expect(plugins).toContainElement(group("acme-tools"));
  });

  describe("a plugin that is off", () => {
    const pluginViews = (dimmed: boolean) =>
      listView({
        sidebar: [
          {
            title: "Plugins",
            groups: [{ key: "plugin:acme-tools", label: "acme-tools", icon: "plugin", count: 2, countLabel: "off", tooltip: "Off", dimmed }],
          },
        ],
      });

    it("is dimmed and counts as off", () => {
      renderSidebar(pluginViews(true));

      expect(group("acme-tools")).toHaveClass("sidebar-row--dimmed");
      expect(group("acme-tools")).toHaveTextContent("off");
    });

    it("is not dimmed while the plugin is on", () => {
      renderSidebar(pluginViews(false));

      expect(group("acme-tools")).not.toHaveClass("sidebar-row--dimmed");
    });

    it("leaves the other groups undimmed", () => {
      renderSidebar();

      expect(group("User")).not.toHaveClass("sidebar-row--dimmed");
    });
  });

  describe("right-clicking a group", () => {
    const PLUGIN = "review-kit@example-tools";
    const GROUP = "plugin:review-kit";
    const withPlugin = () =>
      listView({
        sidebar: [
          { title: null, groups: listView().sidebar[0].groups.slice(0, 1) },
          { title: "Plugins", groups: [{ key: GROUP, label: "review-kit", icon: "plugin", count: 2, countLabel: "2", tooltip: "On", plugin: PLUGIN }] },
        ],
      });
    const renderWithMenu = (view: ListView) => {
      renderSidebar(view);
      render(<MenuHost />);
    };

    it("opens a menu with Uninstall Plugin… on a plugin group", () => {
      renderWithMenu(withPlugin());

      fireEvent.contextMenu(group("review-kit"));

      expect(screen.getByRole("menu", { name: "review-kit" })).toBeInTheDocument();
      expect(screen.getByRole("menuitem", { name: "Uninstall Plugin…" })).toBeInTheDocument();
    });

    it("asks Rust for the removal plan of the group's plugin when Uninstall Plugin… is chosen", async () => {
      renderWithMenu(withPlugin());
      fireEvent.contextMenu(group("review-kit"));

      await userEvent.click(screen.getByRole("menuitem", { name: "Uninstall Plugin…" }));

      expect(mocked.planPluginRemoval).toHaveBeenCalledWith(PLUGIN);
    });

    it("replaces the group with All Items once the uninstall is applied", async () => {
      resetList({ mode: "sources", sidebar: { kind: "group", key: GROUP } });
      useRemoval.setState({ review: null, busy: false, emptiedGroup: null });
      renderWithMenu(withPlugin());
      fireEvent.contextMenu(group("review-kit"));
      await userEvent.click(screen.getByRole("menuitem", { name: "Uninstall Plugin…" }));

      await act(() => applyRemoval());

      expect(useList.getState().sidebar).toEqual({ kind: "all" });
    });

    it("opens no menu on a group without a plugin", () => {
      renderWithMenu(withPlugin());

      fireEvent.contextMenu(group("User"));

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });
  });

  it("shows no caption when no section has a title", () => {
    renderSidebar(listView({ sidebar: [{ title: null, groups: listView().sidebar[0].groups }] }));

    expect(screen.queryByRole("group", { name: "Plugins" })).not.toBeInTheDocument();
  });

  it("keeps the environment, sessions and mode switch before the list has arrived", () => {
    renderSidebar(null);

    expect(group("Environment")).toBeInTheDocument();
    expect(group("Sessions")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Session Preview/ })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Sources" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^User/ })).not.toBeInTheDocument();
  });

  it("marks the group that is clicked as current", async () => {
    resetList({ sidebar: { kind: "group", key: "user" } });
    renderSidebar();

    await userEvent.click(group("Project"));

    expect(group("Project")).toHaveAttribute("aria-current", "true");
    expect(group("User")).not.toHaveAttribute("aria-current");
  });

  it("clears the selection when Environment is clicked", async () => {
    resetList({ sidebar: { kind: "group", key: "user" }, selected: "claude-md:user" });
    renderSidebar();

    await userEvent.click(group("Environment"));

    expect(group("Environment")).toHaveAttribute("aria-current", "true");
    expect(group("User")).not.toHaveAttribute("aria-current");
    expect(useList.getState().selected).toBeNull();
  });

  it("selects the Sessions page", async () => {
    renderSidebar();

    await userEvent.click(group("Sessions"));

    expect(group("Sessions")).toHaveAttribute("aria-current", "true");
  });

  it("shows the current mode as pressed and switches mode on click", async () => {
    renderSidebar();
    const modes = screen.getByRole("radiogroup", { name: "List items by" });
    expect(within(modes).getAllByRole("radio").map((b) => b.textContent)).toEqual(["Sources", "Types", "Files"]);
    expect(screen.getByRole("radio", { name: "Sources" })).toBeChecked();

    await userEvent.click(screen.getByRole("radio", { name: "Files" }));

    expect(screen.getByRole("radio", { name: "Files" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Sources" })).not.toBeChecked();
  });

  describe("glossary tooltips", () => {
    beforeEach(() => {
      mocked.glossary.mockResolvedValue([
        glossaryEntry("environment", "Everything one session loads."),
        glossaryEntry("sessions", "Past sessions and what a new one starts with."),
        glossaryEntry("source:user", "Your profile's own items."),
        glossaryEntry("source:plugin", "Items an installed plugin brings."),
      ]);
    });

    it("explains the Environment and Sessions rows", async () => {
      renderSidebar();

      await waitFor(() => expect(group("Environment")).toHaveAttribute("title", "Everything one session loads."));
      expect(group("Sessions")).toHaveAttribute("title", "Past sessions and what a new one starts with.");
    });

    it("explains a group in Sources mode, after the group's own tooltip", async () => {
      renderSidebar();

      await waitFor(() => expect(group("User")).toHaveAttribute("title", "Your profile's own items."));
      expect(group("Project")).toHaveAttribute("title", "northwind-notes");
    });

    it("gives every plugin group the plugin explanation", async () => {
      renderSidebar();

      await waitFor(() => expect(group("acme-tools")).toHaveAttribute("title", "Items an installed plugin brings."));
    });

    it("explains the groups in Files mode as well", async () => {
      resetList({ mode: "files" });
      renderSidebar();

      await waitFor(() => expect(group("User")).toHaveAttribute("title", "Your profile's own items."));
    });

    it("leaves the groups of Types mode without an explanation", async () => {
      resetList({ mode: "types" });
      renderSidebar();
      await waitFor(() => expect(group("Environment")).toHaveAttribute("title"));

      expect(group("User")).not.toHaveAttribute("title");
    });
  });
});
