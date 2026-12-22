import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./api", async (orig) => ({ ...(await orig<object>()), api: (await import("./test/apiMock")).createApiMock() }));

import { api, type LaunchEvent } from "./api";
import App from "./App";
import { resetEditor, useEditor } from "./editing/state";
import { resetList, useList } from "./list/state";
import { createQueryClient } from "./queries/queryClient";
import { resetStore } from "./state/store";
import { DEFAULT_UI, type createApiMock } from "./test/apiMock";
import { goToItem } from "./test/goTo";
import { SKILL_ID } from "./test/listView";

const mocked = vi.mocked(api, true) as ReturnType<typeof createApiMock> & ReturnType<typeof vi.mocked<typeof api>>;

const renderApp = () => render(<App client={createQueryClient()} />);

/** Rust pushes these as soon as the page calls `launchListen`. */
const launchesOnListen = (...events: LaunchEvent[]) =>
  mocked.launchListen.mockImplementation(async () => {
    events.forEach((event) => mocked.emit("launch", event));
  });

beforeEach(() => {
  vi.clearAllMocks();
  mocked.launchListen.mockResolvedValue(undefined);
  mocked.getUiState.mockResolvedValue(DEFAULT_UI);
  resetStore();
  resetList();
  resetEditor();
});

describe("App", () => {
  it("shows the shell and no alert when nothing failed", async () => {
    renderApp();

    expect(await screen.findByRole("complementary", { name: "Sidebar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Detail" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("marks the window inactive while it does not have the focus", async () => {
    const hasFocus = vi.spyOn(document, "hasFocus").mockReturnValue(true);
    renderApp();
    await screen.findByRole("region", { name: "Items" });
    expect(document.documentElement).not.toHaveAttribute("data-window-blurred");

    hasFocus.mockReturnValue(false);
    fireEvent.blur(window);
    expect(document.documentElement).toHaveAttribute("data-window-blurred");

    hasFocus.mockReturnValue(true);
    fireEvent.focus(window);
    expect(document.documentElement).not.toHaveAttribute("data-window-blurred");
    hasFocus.mockRestore();
  });

  it("shows a launch error that waited for the window as an error toast", async () => {
    launchesOnListen({ type: "error", message: "No such folder: ~/nowhere" });

    renderApp();

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Something went wrong");
    expect(alert).toHaveTextContent("No such folder: ~/nowhere");
  });

  it("shows the error of a later launch as an error toast", async () => {
    renderApp();
    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());

    await act(async () => mocked.emit("launch", { type: "error", message: "Second launch failed" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Something went wrong");
    expect(alert).toHaveTextContent("Second launch failed");
  });

  it("shows no alert for an activate event", async () => {
    launchesOnListen({ type: "activate" });

    renderApp();

    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("logs an error and keeps showing the shell when launchListen rejects", async () => {
    mocked.launchListen.mockRejectedValue({ kind: "internal", message: "Lock poisoned", field: null });

    renderApp();

    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith("A launch event failed while asking for held events (internal)"));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("logs an error and keeps showing the shell when listening for launch events fails", async () => {
    const original = mocked.on.getMockImplementation();
    const refuse = vi.fn().mockRejectedValue({ kind: "internal", message: "No event bus", field: null });
    mocked.on.mockImplementation((event, handler) => (event === "launch" ? refuse() : original!(event, handler)));

    try {
      renderApp();

      await screen.findByRole("region", { name: "Items" });
      await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith("A launch event failed while listening (internal)"));
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    } finally {
      mocked.on.mockImplementation(original!);
    }
  });

  it("logs an error and keeps showing the shell when handling a launch event fails", async () => {
    renderApp();
    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());
    await vi.waitFor(() => expect(useList.getState().restored).toBe(true));

    await act(async () => mocked.emit("launch", { type: "select", target: null, mode: null, edit: false } as unknown as LaunchEvent));

    await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith("A launch event failed while handling it (io)"));
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
  });

  describe("a select launch event", () => {
    const target = goToItem();

    it("selects the item in the current mode", async () => {
      launchesOnListen({ type: "select", target, mode: null, edit: false });

      renderApp();

      await vi.waitFor(() => expect(useList.getState().selected).toBe(SKILL_ID));
      expect(screen.getByRole("radio", { name: "Sources" })).toBeChecked();
      expect(screen.queryByRole("article", { name: "Editing Release Notes" })).not.toBeInTheDocument();
    });

    it("switches to Files mode and selects the item's file when it names that mode", async () => {
      launchesOnListen({ type: "select", target, mode: "files", edit: false });

      renderApp();

      await vi.waitFor(() => expect(useList.getState().selected).toBe(target.places.file));
      expect(await screen.findByRole("radio", { name: "Files" })).toBeChecked();
    });

    it("opens the item in the editor when it asks to edit", async () => {
      launchesOnListen({ type: "select", target, mode: null, edit: true });

      renderApp();

      expect(await screen.findByRole("article", { name: "Editing Release Notes" })).toBeInTheDocument();
      expect(mocked.itemDraft).toHaveBeenCalledWith(SKILL_ID);
    });

    it("handles two events emitted back to back in order, so the later one stays selected", async () => {
      const first = goToItem({ id: "claude-md:user", places: { sources: "user", types: null, files: null, item: "claude-md:user", file: null } });
      launchesOnListen(
        { type: "select", target: first, mode: null, edit: false },
        { type: "select", target, mode: null, edit: false },
      );

      renderApp();

      await vi.waitFor(() => expect(useList.getState().selected).toBe(SKILL_ID));
      await screen.findByRole("option", { name: "Release Notes" });
      expect(useList.getState().selected).toBe(SKILL_ID);
    });

    it("selects the item when the event arrives after the page has mounted", async () => {
      renderApp();
      await screen.findByRole("region", { name: "Items" });
      await vi.waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());

      await act(async () => mocked.emit("launch", { type: "select", target, mode: null, edit: false }));

      await vi.waitFor(() => expect(useList.getState().selected).toBe(SKILL_ID));
    });
  });

  describe("the list", () => {
    it("shows the items Rust lists once the saved state is restored", async () => {
      renderApp();

      expect(await screen.findByRole("option", { name: "CLAUDE.md" })).toBeInTheDocument();
      expect(screen.getByRole("radio", { name: "Sources" })).toBeChecked();
    });

    it("comes back in the mode and sidebar group it was left in", async () => {
      mocked.getUiState.mockResolvedValue({ ...DEFAULT_UI, sidebarMode: "files", sidebarSelection: { kind: "group", key: "user" } });

      renderApp();

      expect(await screen.findByRole("radio", { name: "Files" })).toBeChecked();
      expect(await screen.findByRole("button", { name: /^User/ })).toHaveAttribute("aria-current", "page");
      await vi.waitFor(() =>
        expect(mocked.listView).toHaveBeenCalledWith({ mode: "files", group: "user", search: "", everySessionOnly: false, sortByCost: false }),
      );
    });

    it("hides the sidebar when it was left hidden", async () => {
      mocked.getUiState.mockResolvedValue({ ...DEFAULT_UI, sidebarHidden: true });

      renderApp();

      await screen.findByRole("region", { name: "Items" });
      await vi.waitFor(() => expect(screen.queryByRole("complementary", { name: "Sidebar" })).not.toBeInTheDocument());
    });
  });

  describe("editing", () => {
    async function selectSkill() {
      renderApp();
      await userEvent.click(await screen.findByRole("option", { name: /Release Notes/ }));
      await vi.waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));
      await screen.findByRole("heading", { name: "Release Notes" });
    }

    it("restores the review's layout Rust remembered", async () => {
      mocked.reviewLayout.mockResolvedValue("sideBySide");

      renderApp();

      await vi.waitFor(() => expect(useEditor.getState().layout).toBe("sideBySide"));
    });

    it("opens the editor on the Item menu's Edit and the review on its Save", async () => {
      await selectSkill();

      await act(async () => mocked.emit("page_command", "item.edit"));
      expect(await screen.findByRole("article", { name: "Editing Release Notes" })).toBeInTheDocument();
      await act(async () => mocked.emit("page_command", "item.save"));

      expect(await screen.findByRole("dialog", { name: "Save Release Notes" })).toBeInTheDocument();
      expect(mocked.planItemEdit).toHaveBeenCalledWith(SKILL_ID, expect.objectContaining({ kind: "markdown" }), "base-1");
    });

    it("ignores the Item menu's Save while the item is only being read", async () => {
      await selectSkill();

      await act(async () => mocked.emit("page_command", "item.save"));

      expect(screen.queryByRole("dialog", { name: "Save Release Notes" })).not.toBeInTheDocument();
    });

    it("shows the editor again after the review is applied", async () => {
      await selectSkill();
      await act(async () => mocked.emit("page_command", "item.edit"));
      await screen.findByRole("article", { name: "Editing Release Notes" });
      await act(async () => mocked.emit("page_command", "item.save"));

      await userEvent.click(await screen.findByRole("button", { name: "Apply" }));

      await vi.waitFor(() => expect(mocked.applyPlan).toHaveBeenCalledWith("plan-1"));
      expect(await screen.findByRole("article", { name: "Editing Release Notes" })).toBeInTheDocument();
      expect(screen.queryByRole("dialog", { name: "Save Release Notes" })).not.toBeInTheDocument();
    });
  });

  describe("page commands from the menus", () => {
    it("switches the list's mode on the View menu's Files", async () => {
      renderApp();
      await screen.findByRole("option", { name: "CLAUDE.md" });
      await vi.waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));

      await act(async () => mocked.emit("page_command", "view.files"));

      expect(screen.getByRole("radio", { name: "Files" })).toBeChecked();
    });

    it("toggles Every Session Only on the View menu's item", async () => {
      renderApp();
      await screen.findByRole("option", { name: "CLAUDE.md" });
      await vi.waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));

      await act(async () => mocked.emit("page_command", "list.everySessionOnly"));

      expect(screen.getByRole("button", { name: "Every Session Only" })).toHaveAttribute("aria-pressed", "true");
    });

    it("hides and shows the sidebar on the View menu's Toggle Sidebar", async () => {
      renderApp();
      await screen.findByRole("complementary", { name: "Sidebar" });
      await vi.waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));

      await act(async () => mocked.emit("page_command", "view.toggleSidebar"));
      expect(screen.queryByRole("complementary", { name: "Sidebar" })).not.toBeInTheDocument();

      await act(async () => mocked.emit("page_command", "view.toggleSidebar"));
      expect(screen.getByRole("complementary", { name: "Sidebar" })).toBeInTheDocument();
    });

    it("opens the command palette on the menu's Command Palette", async () => {
      renderApp();
      await vi.waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));

      await act(async () => mocked.emit("page_command", "palette.open"));

      expect(await screen.findByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    });
  });
});
