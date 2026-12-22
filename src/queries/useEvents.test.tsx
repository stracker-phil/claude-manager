import { QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type EventName, type EventPayloads, type MenuShortcut } from "../api";
import { DEFAULT_SETTINGS, DEFAULT_STATUS, type createApiMock } from "../test/apiMock";
import { DEMO_PROFILE, DEMO_PROJECT, environment } from "../test/environment";
import { itemDetail } from "../test/itemDetail";
import { historyEntry, historyInfo } from "../test/history";
import { SKILL_ID, SKILL_PATH, listView } from "../test/listView";
import { overview, sessionPreview } from "../test/overview";
import { SESSION_ID, sessionDetail, sessionList } from "../test/sessions";
import { createQueryClient } from "./queryClient";
import { useAppStatus } from "./useAppStatus";
import { useEnvironment, useProfileEntries, useProfiles, useRecentProjects } from "./useEnvironment";
import { useEvents } from "./useEvents";
import { useFileHistory, useHistoryInfo } from "./useHistory";
import { useItemDetail } from "./useItemDetail";
import { useLaunchUnavailable } from "./useLaunch";
import { useListView } from "./useListView";
import { useMenuCommands } from "./useMenuCommands";
import { useMenuShortcuts } from "./useMenuShortcuts";
import { useOverview, usePreviewSwitches, useSessionPreview } from "./useOverview";
import { useSessionDetail, useSessionList } from "./useSessions";
import { SETTINGS_KEY, useSettings } from "./useSettings";
import { useSelectionSummary, useStatusHints } from "./useStatusBar";

const mocked = vi.mocked(api, true);
const SUMMARY_QUERY = { mode: "sources", group: null, search: "", everySessionOnly: false, sortByCost: false } as const;
const emit = <E extends EventName>(event: E, payload: EventPayloads[E] = null as EventPayloads[E]) =>
  act(async () => (api as ReturnType<typeof createApiMock>).emit(event, payload));

const menuItem = (key: string): MenuShortcut => ({ menu: "File", label: "Quit", command: "app:quit", defaultKey: "Mod+Q", key });

function wrapper({ children }: { children: ReactNode }) {
  return <QueryClientProvider client={createQueryClient()}>{children}</QueryClientProvider>;
}

function renderReads() {
  return renderHook(
    () => {
      useEvents();
      return {
        settings: useSettings().data,
        shortcuts: useMenuShortcuts().data,
        commands: useMenuCommands().data,
        status: useAppStatus().data,
        environment: useEnvironment().data,
        profiles: useProfiles().data,
        recent: useRecentProjects().data,
        profileEntries: useProfileEntries().data,
        list: useListView({ mode: "sources", group: null, search: "", everySessionOnly: false, sortByCost: false }, true).data,
        detail: useItemDetail(SKILL_ID).data,
        overview: useOverview().data,
        preview: useSessionPreview().data,
        previewSwitches: usePreviewSwitches().data,
        sessions: useSessionList().data,
        session: useSessionDetail(SESSION_ID).data,
        fileHistory: useFileHistory(SKILL_PATH).data,
        historyInfo: useHistoryInfo().data,
        launchUnavailable: useLaunchUnavailable().data,
        summary: useSelectionSummary(SUMMARY_QUERY, { kind: "environment" }, null, true).data,
        hints: useStatusHints().data,
      };
    },
    { wrapper },
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.getSettings.mockResolvedValue(DEFAULT_SETTINGS);
  mocked.menuShortcuts.mockResolvedValue([menuItem("Mod+Q")]);
  mocked.getEnvironment.mockResolvedValue(environment());
  mocked.listProfiles.mockResolvedValue([]);
  mocked.recentProjects.mockResolvedValue([]);
  mocked.profileEntries.mockResolvedValue([]);
  mocked.listView.mockResolvedValue(listView());
  mocked.itemDetail.mockResolvedValue(itemDetail());
  mocked.getOverview.mockResolvedValue(overview());
  mocked.sessionPreview.mockImplementation(async () => sessionPreview());
  mocked.previewSwitches.mockResolvedValue({ off: [], on: [] });
  mocked.sessionList.mockImplementation(async () => sessionList());
  mocked.sessionDetail.mockImplementation(async (id: string) => sessionDetail({ id }));
  mocked.menuCommands.mockResolvedValue([{ menu: "File", label: "Quit", command: "app:quit", key: "Mod+Q", enabled: true }]);
  mocked.fileHistory.mockResolvedValue([]);
  mocked.historyInfo.mockResolvedValue(historyInfo({ entries: 0, text: "No changes kept" }));
  mocked.launchUnavailable.mockResolvedValue(null);
});

describe("useEvents", () => {
  it("reads the settings again on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.settings?.appearance).toBe("default"));
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });

    await emit("settings_changed");

    await waitFor(() => expect(result.current.settings?.appearance).toBe("dark"));
  });

  it("reads the menu's shortcuts again on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.shortcuts?.[0].key).toBe("Mod+Q"));
    mocked.menuShortcuts.mockResolvedValue([menuItem("Mod+J")]);

    await emit("settings_changed");

    await waitFor(() => expect(result.current.shortcuts?.[0].key).toBe("Mod+J"));
  });

  it("reads the palette's menu commands again on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.commands?.[0].key).toBe("Mod+Q"));
    mocked.menuCommands.mockResolvedValue([{ menu: "File", label: "Quit", command: "app:quit", key: "Mod+J", enabled: true }]);

    await emit("settings_changed");

    await waitFor(() => expect(result.current.commands?.[0].key).toBe("Mod+J"));
  });

  it("reads the environment again on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.environment?.totals.label).toBe("≈ 18.4k"));
    mocked.getEnvironment.mockResolvedValue(environment({ totals: { ...environment().totals, label: "≈ 20.0k" } }));

    await emit("settings_changed");

    await waitFor(() => expect(result.current.environment?.totals.label).toBe("≈ 20.0k"));
  });

  it("reads the environment, profiles and recent projects again on environment_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.environment?.project?.name).toBe("northwind-notes"));
    await waitFor(() => expect(result.current.profiles).toEqual([]));
    await waitFor(() => expect(result.current.recent).toEqual([]));
    mocked.getEnvironment.mockResolvedValue(environment({ project: null }));
    mocked.listProfiles.mockResolvedValue([DEMO_PROFILE]);
    mocked.recentProjects.mockResolvedValue([DEMO_PROJECT]);

    await emit("environment_changed", "selection");

    await waitFor(() => expect(result.current.environment?.project).toBeNull());
    await waitFor(() => expect(result.current.profiles).toEqual([DEMO_PROFILE]));
    await waitFor(() => expect(result.current.recent).toEqual([DEMO_PROJECT]));
  });

  it.each<[EventName, EventPayloads[EventName]]>([
    ["settings_changed", null],
    ["environment_changed", "files"],
  ])("reads Settings' profile entries again on %s", async (event, payload) => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.profileEntries).toEqual([]));
    const entry = { profile: DEMO_PROFILE, origin: "default", note: "Claude Code's default", removable: false } as const;
    mocked.profileEntries.mockResolvedValue([entry]);

    await emit(event, payload);

    await waitFor(() => expect(result.current.profileEntries).toEqual([entry]));
  });

  it("reads the profiles again on settings_changed, for the folders added in Settings", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.profiles).toEqual([]));
    mocked.listProfiles.mockResolvedValue([DEMO_PROFILE]);

    await emit("settings_changed");

    await waitFor(() => expect(result.current.profiles).toEqual([DEMO_PROFILE]));
  });

  it.each<[EventName, EventPayloads[EventName]]>([
    ["settings_changed", null],
    ["environment_changed", "files"],
  ])("reads the list again on %s",async (event, payload) => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.list?.sidebar[0].groups[0].count).toBe(4));
    mocked.listView.mockResolvedValue(
      listView({ sidebar: [{ title: null, groups: [{ ...listView().sidebar[0].groups[0], count: 7, countLabel: "7" }] }] }),
    );

    await emit(event, payload);

    await waitFor(() => expect(result.current.list?.sidebar[0].groups[0].count).toBe(7));
  });

  it.each<[EventName, EventPayloads[EventName]]>([
    ["settings_changed", null],
    ["environment_changed", "files"],
  ])("reads the open item's detail again on %s", async (event, payload) => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.detail?.title).toBe("Release Notes"));
    mocked.itemDetail.mockResolvedValue(itemDetail({ title: "Release Notes (edited)" }));

    await emit(event, payload);

    await waitFor(() => expect(result.current.detail?.title).toBe("Release Notes (edited)"));
  });

  it.each<[EventName, EventPayloads[EventName]]>([
    ["settings_changed", null],
    ["environment_changed", "files"],
  ])("reads the overview and the session preview again on %s", async (event, payload) => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.overview?.everySession).toBe("≈ 18.4k"));
    await waitFor(() => expect(result.current.preview?.total).toBe("≈ 18.4k"));
    mocked.getOverview.mockResolvedValue(overview({ everySession: "≈ 20.0k" }));
    mocked.sessionPreview.mockImplementation(async () => sessionPreview({ total: "≈ 20.0k" }));

    await emit(event, payload);

    await waitFor(() => expect(result.current.overview?.everySession).toBe("≈ 20.0k"));
    await waitFor(() => expect(result.current.preview?.total).toBe("≈ 20.0k"));
  });

  it("reads the session preview, its switches and the palette's menu commands again on preview_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.preview?.total).toBe("≈ 18.4k"));
    await waitFor(() => expect(result.current.previewSwitches).toEqual({ off: [], on: [] }));
    await waitFor(() => expect(result.current.commands?.[0].checked).toBeUndefined());
    mocked.sessionPreview.mockImplementation(async () => sessionPreview({ total: "≈ 16k" }));
    mocked.previewSwitches.mockResolvedValue({ off: ["user"], on: [] });
    mocked.menuCommands.mockResolvedValue([{ menu: "Preview", label: "Include User", command: "preview:include:user", key: null, checked: false, enabled: true }]);

    await emit("preview_changed");

    await waitFor(() => expect(result.current.preview?.total).toBe("≈ 16k"));
    await waitFor(() => expect(result.current.previewSwitches).toEqual({ off: ["user"], on: [] }));
    await waitFor(() => expect(result.current.commands?.[0].checked).toBe(false));
  });

  it("reads the preview's switches again on environment_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.previewSwitches).toEqual({ off: [], on: [] }));
    mocked.previewSwitches.mockResolvedValue({ off: ["user"], on: [] });

    await emit("environment_changed", "selection");

    await waitFor(() => expect(result.current.previewSwitches).toEqual({ off: ["user"], on: [] }));
  });

  it("reads the session list again on environment_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.sessions?.rows).toHaveLength(2));
    mocked.sessionList.mockImplementation(async () => sessionList({ rows: sessionList().rows.slice(0, 1) }));

    await emit("environment_changed", "selection");

    await waitFor(() => expect(result.current.sessions?.rows).toHaveLength(1));
  });

  it.each<[EventName, EventPayloads[EventName]]>([
    ["settings_changed", null],
    ["environment_changed", "files"],
  ])("reads a session's detail again on %s", async (event, payload) => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.session?.title).toBe("Tidy the release notes"));
    mocked.sessionDetail.mockImplementation(async (id: string) => sessionDetail({ id, title: "Tidy the release notes (renamed)" }));

    await emit(event, payload);

    await waitFor(() => expect(result.current.session?.title).toBe("Tidy the release notes (renamed)"));
  });

  it("leaves the session list alone on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.sessions?.rows).toHaveLength(2));
    mocked.sessionList.mockImplementation(async () => sessionList({ rows: [] }));
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });

    await emit("settings_changed");
    await waitFor(() => expect(result.current.settings?.appearance).toBe("dark"));

    expect(result.current.sessions?.rows).toHaveLength(2);
  });

  it("leaves the environment alone on preview_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.environment?.totals.label).toBe("≈ 18.4k"));
    mocked.getEnvironment.mockResolvedValue(environment({ totals: { ...environment().totals, label: "≈ 20.0k" } }));
    mocked.previewSwitches.mockResolvedValue({ off: ["user"], on: [] });

    await emit("preview_changed");
    await waitFor(() => expect(result.current.previewSwitches?.off).toEqual(["user"]));

    expect(result.current.environment?.totals.label).toBe("≈ 18.4k");
  });

  it.each<[EventName, EventPayloads[EventName]]>([
    ["settings_changed", null],
    ["environment_changed", "files"],
  ])("reads the status bar's selection summary again on %s", async (event, payload) => {
    mocked.selectionSummary.mockResolvedValue("4 items · ≈ 420");
    const { result } = renderReads();
    await waitFor(() => expect(result.current.summary).toBe("4 items · ≈ 420"));
    mocked.selectionSummary.mockResolvedValue("5 items · ≈ 510");

    await emit(event, payload);

    await waitFor(() => expect(result.current.summary).toBe("5 items · ≈ 510"));
  });

  it("reads the status bar's key hints again on settings_changed", async () => {
    mocked.statusHints.mockResolvedValue([{ label: "Palette", key: "Mod+K", command: "page:palette.open" }]);
    const { result } = renderReads();
    await waitFor(() => expect(result.current.hints?.[0].key).toBe("Mod+K"));
    mocked.statusHints.mockResolvedValue([{ label: "Palette", key: "Mod+J", command: "page:palette.open" }]);

    await emit("settings_changed");

    await waitFor(() => expect(result.current.hints?.[0].key).toBe("Mod+J"));
  });

  it("leaves the status bar's key hints alone on environment_changed", async () => {
    mocked.statusHints.mockResolvedValue([{ label: "Palette", key: "Mod+K", command: "page:palette.open" }]);
    const { result } = renderReads();
    await waitFor(() => expect(result.current.hints?.[0].key).toBe("Mod+K"));
    mocked.statusHints.mockResolvedValue([{ label: "Palette", key: "Mod+J", command: "page:palette.open" }]);

    await emit("environment_changed", "files");
    await waitFor(() => expect(result.current.environment).toBeDefined());

    expect(result.current.hints?.[0].key).toBe("Mod+K");
  });

  it("asks again why Launch Claude Code is off on environment_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.launchUnavailable).toBeNull());
    mocked.launchUnavailable.mockResolvedValue("Claude Code isn't installed");

    await emit("environment_changed", "files");

    await waitFor(() => expect(result.current.launchUnavailable).toBe("Claude Code isn't installed"));
  });

  it("leaves the reason Launch Claude Code is off alone on history_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.launchUnavailable).toBeNull());
    await waitFor(() => expect(result.current.historyInfo).toBeDefined());
    mocked.launchUnavailable.mockResolvedValue("Claude Code isn't installed");

    await emit("history_changed");
    await waitFor(() => expect(result.current.historyInfo).toBeDefined());

    expect(result.current.launchUnavailable).toBeNull();
  });

  it("reads a file's history and the history's info again on history_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.fileHistory).toEqual([]));
    await waitFor(() => expect(result.current.historyInfo?.entries).toBe(0));
    mocked.fileHistory.mockResolvedValue([historyEntry()]);
    mocked.historyInfo.mockResolvedValue(historyInfo({ entries: 1, text: "1 change kept" }));

    await emit("history_changed");

    await waitFor(() => expect(result.current.fileHistory).toEqual([historyEntry()]));
    await waitFor(() => expect(result.current.historyInfo?.entries).toBe(1));
  });

  it("leaves the history alone on settings_changed and environment_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.fileHistory).toEqual([]));
    mocked.fileHistory.mockResolvedValue([historyEntry()]);

    await emit("settings_changed");
    await emit("environment_changed", "files");
    await waitFor(() => expect(result.current.environment).toBeDefined());

    expect(result.current.fileHistory).toEqual([]);
  });

  it("leaves the settings alone on history_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.settings?.appearance).toBe("default"));
    await waitFor(() => expect(result.current.historyInfo).toBeDefined());
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });

    await emit("history_changed");
    await waitFor(() => expect(result.current.historyInfo).toBeDefined());

    expect(result.current.settings?.appearance).toBe("default");
  });

  it("leaves the settings alone on environment_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.settings?.appearance).toBe("default"));
    await waitFor(() => expect(result.current.environment).toBeDefined());
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });

    await emit("environment_changed", "files");
    await waitFor(() => expect(result.current.environment).toBeDefined());

    expect(result.current.settings?.appearance).toBe("default");
  });

  it("leaves the reads alone on an event that makes none stale", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.settings?.appearance).toBe("default"));
    await waitFor(() => expect(result.current.shortcuts?.[0].key).toBe("Mod+Q"));
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });
    mocked.menuShortcuts.mockResolvedValue([menuItem("Mod+J")]);

    await emit("launch");

    expect(result.current.settings?.appearance).toBe("default");
    expect(result.current.shortcuts?.[0].key).toBe("Mod+Q");
  });

  it("reads once more, not once per event, when a burst of events arrives while a read runs", async () => {
    const reads: Array<(settings: typeof DEFAULT_SETTINGS) => void> = [];
    mocked.getSettings.mockImplementation(() => new Promise((resolve) => reads.push(resolve)));
    const { result } = renderReads();
    await waitFor(() => expect(reads).toHaveLength(1));

    await emit("settings_changed");
    await emit("settings_changed");
    await emit("settings_changed");
    reads[0](DEFAULT_SETTINGS);
    await waitFor(() => expect(reads).toHaveLength(2));
    reads[1]({ ...DEFAULT_SETTINGS, appearance: "dark" });

    await waitFor(() => expect(result.current.settings?.appearance).toBe("dark"));
    await new Promise((resolve) => setTimeout(resolve, 30));
    expect(reads).toHaveLength(2);
  });

  describe("while the window is hidden", () => {
    const setVisibility = (state: "visible" | "hidden") =>
      Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
    const show = () => act(async () => {
      setVisibility("visible");
      document.dispatchEvent(new Event("visibilitychange"));
    });

    afterEach(() => {
      Reflect.deleteProperty(document, "visibilityState");
    });

    it("reads nothing on an event and catches up once the window shows again", async () => {
      const { result } = renderReads();
      await waitFor(() => expect(result.current.settings?.appearance).toBe("default"));
      setVisibility("hidden");
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });

      await emit("settings_changed");
      await new Promise((resolve) => setTimeout(resolve, 30));
      expect(result.current.settings?.appearance).toBe("default");
      await show();

      await waitFor(() => expect(result.current.settings?.appearance).toBe("dark"));
    });

    it("leaves the reads that did not go stale alone when the window shows again", async () => {
      const { result } = renderReads();
      await waitFor(() => expect(result.current.settings?.appearance).toBe("default"));
      await waitFor(() => expect(result.current.historyInfo).toBeDefined());
      setVisibility("hidden");
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });
      mocked.historyInfo.mockResolvedValue(historyInfo({ entries: 3, text: "3 changes kept" }));

      await emit("settings_changed");
      await show();

      await waitFor(() => expect(result.current.settings?.appearance).toBe("dark"));
      expect(result.current.historyInfo?.entries).toBe(0);
    });
  });

  it("stops listening when it unmounts", async () => {
    const client = createQueryClient();
    client.setQueryData(SETTINGS_KEY, DEFAULT_SETTINGS);
    const { unmount } = renderHook(() => useEvents(), {
      wrapper: ({ children }: { children: ReactNode }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>,
    });
    await act(async () => {});

    unmount();
    await act(async () => {});
    await emit("settings_changed");

    expect(client.getQueryState(SETTINGS_KEY)?.isInvalidated).toBe(false);
  });

  it("leaves the app's status alone on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.status?.version).toBe("1.2.3"));
    mocked.appStatus.mockResolvedValue({ ...DEFAULT_STATUS, version: "9.9.9" });

    await emit("settings_changed");
    await waitFor(() => expect(result.current.settings).toBeDefined());

    expect(result.current.status?.version).toBe("1.2.3");
  });
});
