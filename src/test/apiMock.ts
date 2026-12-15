import { createEventHub, mockApi, type EventHub, type MockedApi } from "@burrow/ui/testing";
import type { Api, AppStatus, ExportRequest, EventPayloads, Operation, PaneLayout, PaneWidths, Settings, TerminalInfo, UiState } from "../api";
import { editForm, fileDiff, noErrors, planView } from "./editing";
import { environment } from "./environment";
import { itemDetail } from "./itemDetail";
import { listView } from "./listView";
import { landing, landingRow, newFileForm, newItemForm, operationCheck, transferForm } from "./operations";
import { overview, sessionPreview } from "./overview";
import { EXPORT_PATH, exportPreview, sessionDetail, sessionList } from "./sessions";

/** Rust's default pane widths and limits (`store/ui.rs`). */
export const PANE_LAYOUT: PaneLayout = {
  widths: { sidebar: 248, list: 420 },
  sidebar: { min: 200, max: 360, default: 248 },
  list: { min: 300, max: 640, default: 420 },
};

export const DEFAULT_SETTINGS: Settings = { appearance: "default", shortcuts: {}, coreTokens: 16000, warnAbove: 30000, contextWindows: [{ window: 200000, label: "200k", selected: true }, { window: 1000000, label: "1M", selected: false }], terminal: "terminal", recordUsage: true };

/** The terminal apps of a Mac that has only Terminal. */
export const DEFAULT_TERMINALS: TerminalInfo[] = [
  { app: "terminal", name: "Terminal", installed: true },
  { app: "iterm", name: "iTerm", installed: false },
  { app: "ghostty", name: "Ghostty", installed: false },
  { app: "warp", name: "Warp", installed: false },
];

/** How the main window starts when nothing was saved. */
export const DEFAULT_UI: UiState = {
  sidebarHidden: false,
  sidebarMode: "sources",
  sidebarSelection: { kind: "all" },
  selected: null,
  everySessionOnly: false,
  sortByCost: false,
};

/** The status of an installed release build. */
export const DEFAULT_STATUS: AppStatus = {
  name: "Claude Manager",
  version: "1.2.3",
  debug: false,
  dataFolder: "~/Library/Application Support/com.example.claude-manager",
  logFolder: "~/Library/Logs/com.example.claude-manager",
  socket: "~/Library/Application Support/com.example.claude-manager/cli.sock",
  commandLine: { path: "~/.local/bin/claude-manager", link: "installed" },
  resetAtLaunch: [],
};

/** A fake `api` for UI tests: each function a Vitest mock around its default; `emit` plays an event from Rust to
 *  the listeners. */
export function createApiMock(): MockedApi<Api> & Pick<EventHub<EventPayloads>, "emit"> {
  const events = createEventHub<EventPayloads>();
  const getEnvironmentValue = environment();
  const listViewValue = listView();
  const getOverviewValue = overview();
  const checkDraftValue = noErrors();
  const planItemEditValue = planView();
  const api = mockApi<Api>({
    openUrl: async () => undefined,
    logError: async () => undefined,
    launchListen: async () => undefined,
    runCommand: async () => undefined,
    menuCommands: async () => [],
    menuShortcuts: async () => [],
    statusHints: async () => [],
    pauseMenuKeys: async () => undefined,
    appStatus: async () => DEFAULT_STATUS,
    getSettings: async () => DEFAULT_SETTINGS,
    setAppearance: async () => undefined,
    setShortcut: async () => undefined,
    reassignShortcut: async () => undefined,
    resetShortcut: async () => undefined,
    setCoreTokens: async () => undefined,
    setWarnAbove: async () => undefined,
    setContextWindow: async () => undefined,
    setTerminal: async () => undefined,
    setRecordUsage: async () => undefined,
    usageRecord: async () => undefined,
    listTerminals: async () => DEFAULT_TERMINALS,
    launchUnavailable: async () => null,
    getEnvironment: async () => getEnvironmentValue,
    selectProject: async () => undefined,
    selectProfile: async () => undefined,
    listProfiles: async () => [],
    recentProjects: async () => [],
    profileEntries: async () => [],
    chooseProfileDir: async () => undefined,
    removeProfileDir: async () => undefined,
    reloadEnvironment: async () => undefined,
    listView: async () => listViewValue,
    selectionSummary: async () => "",
    itemDetail: async (id: string) => itemDetail({ id }),
    getOverview: async () => getOverviewValue,
    sessionPreview: async () => sessionPreview(),
    sessionList: async () => sessionList(),
    sessionDetail: async (id: string) => sessionDetail({ id }),
    resumeSession: async () => "claude --resume",
    sessionExportPreview: async (request: ExportRequest) => exportPreview(request),
    saveSessionExport: async () => EXPORT_PATH,
    previewSwitches: async () => ({ off: [], on: [] }),
    goToItems: async () => [],
    noteItemOpened: async () => undefined,
    glossary: async () => [],
    revealInFinder: async () => undefined,
    getUiState: async () => DEFAULT_UI,
    saveUiState: async () => undefined,
    itemDraft: async (id: string) => editForm({ id }),
    checkDraft: async () => checkDraftValue,
    planItemEdit: async () => planItemEditValue,
    applyPlan: async () => undefined,
    discardPlan: async () => undefined,
    selectEnvironment: async () => undefined,
    newItemForm: async () => newItemForm(),
    checkNewItem: async () => operationCheck(),
    planNewItem: async () => planView(),
    newFileForm: async () => newFileForm(),
    checkNewFile: async () => operationCheck(),
    planNewFile: async () => planView(),
    transferForm: async (operation: Operation, id: string) => transferForm({ operation, id }),
    checkTransfer: async () => operationCheck(),
    planTransfer: async () => planView(),
    applyOperation: async () => landing(),
    planRemoval: async () => planView(),
    planPluginRemoval: async () => planView(),
    applyRemoval: async () => "Move Skill Release notes to the Trash",
    landingRow: async () => landingRow(),
    fileHistory: async () => [],
    historyChanges: async () => fileDiff(),
    planRevert: async () => planView(),
    historyInfo: async () => ({ entries: 0, text: "No changes kept · the last 200, for 30 days" }),
    clearHistory: async () => undefined,
    reviewLayout: async () => "inline",
    setReviewLayout: async () => undefined,
    paneLayout: async () => PANE_LAYOUT,
    setPaneWidths: async (widths: PaneWidths) => ({ ...PANE_LAYOUT, widths }),
    setUnsavedChanges: async () => undefined,
    on: events.listen,
  });
  return { ...api, emit: events.emit };
}
