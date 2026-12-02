import { vi } from "vitest";
import type { Api, AppStatus, EventName, ExportRequest, EventPayloads, Operation, PaneLayout, PaneWidths, Settings, TerminalInfo, UiState } from "../api";
import { editForm, fileDiff, noErrors, planView } from "./editing";
import { environment } from "./environment";
import { itemDetail } from "./itemDetail";
import { listView } from "./listView";
import { landing, landingRow, newFileForm, newItemForm, operationCheck, transferForm } from "./operations";
import { overview, sessionPreview } from "./overview";
import { EXPORT_PATH, exportPreview, sessionDetail, sessionList } from "./sessions";

type Handler = (payload: unknown) => void;

/** The settings a fresh install starts with. */
/** Rust's default pane widths and limits (`store/ui.rs`). */
export const PANE_LAYOUT: PaneLayout = {
  widths: { sidebar: 248, list: 420 },
  sidebar: { min: 200, max: 360, default: 248 },
  list: { min: 300, max: 640, default: 420 },
};

export const DEFAULT_SETTINGS: Settings = { appearance: "default", shortcuts: {}, coreTokens: 16000, warnAbove: 30000, contextWindows: [{ window: 200000, label: "200k", selected: true }, { window: 1000000, label: "1M", selected: false }], terminal: "terminal" };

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
};

/** A fake `api` for UI tests; `emit` plays an event from Rust to the listeners. */
export function createApiMock(): Api & { emit: <E extends EventName>(event: E, payload: EventPayloads[E]) => void } {
  const byEvent = new Map<string, Set<Handler>>();
  return {
    openUrl: vi.fn().mockResolvedValue(undefined),
    logError: vi.fn().mockResolvedValue(undefined),
    launchListen: vi.fn().mockResolvedValue(undefined),
    runCommand: vi.fn().mockResolvedValue(undefined),
    menuCommands: vi.fn().mockResolvedValue([]),
    menuShortcuts: vi.fn().mockResolvedValue([]),
    statusHints: vi.fn().mockResolvedValue([]),
    pauseMenuKeys: vi.fn().mockResolvedValue(undefined),
    appStatus: vi.fn().mockResolvedValue(DEFAULT_STATUS),
    getSettings: vi.fn().mockResolvedValue(DEFAULT_SETTINGS),
    setAppearance: vi.fn().mockResolvedValue(undefined),
    setShortcut: vi.fn().mockResolvedValue(undefined),
    reassignShortcut: vi.fn().mockResolvedValue(undefined),
    resetShortcut: vi.fn().mockResolvedValue(undefined),
    setCoreTokens: vi.fn().mockResolvedValue(undefined),
    setWarnAbove: vi.fn().mockResolvedValue(undefined),
    setContextWindow: vi.fn().mockResolvedValue(undefined),
    setTerminal: vi.fn().mockResolvedValue(undefined),
    listTerminals: vi.fn().mockResolvedValue(DEFAULT_TERMINALS),
    launchUnavailable: vi.fn().mockResolvedValue(null),
    getEnvironment: vi.fn().mockResolvedValue(environment()),
    selectProject: vi.fn().mockResolvedValue(undefined),
    selectProfile: vi.fn().mockResolvedValue(undefined),
    listProfiles: vi.fn().mockResolvedValue([]),
    recentProjects: vi.fn().mockResolvedValue([]),
    profileEntries: vi.fn().mockResolvedValue([]),
    chooseProfileDir: vi.fn().mockResolvedValue(undefined),
    removeProfileDir: vi.fn().mockResolvedValue(undefined),
    reloadEnvironment: vi.fn().mockResolvedValue(undefined),
    listView: vi.fn().mockResolvedValue(listView()),
    selectionSummary: vi.fn().mockResolvedValue(""),
    itemDetail: vi.fn().mockImplementation(async (id: string) => itemDetail({ id })),
    getOverview: vi.fn().mockResolvedValue(overview()),
    sessionPreview: vi.fn().mockImplementation(async () => sessionPreview()),
    sessionList: vi.fn().mockImplementation(async () => sessionList()),
    sessionDetail: vi.fn().mockImplementation(async (id: string) => sessionDetail({ id })),
    resumeSession: vi.fn().mockResolvedValue("claude --resume"),
    sessionExportPreview: vi.fn().mockImplementation(async (request: ExportRequest) => exportPreview(request)),
    saveSessionExport: vi.fn().mockResolvedValue(EXPORT_PATH),
    previewSwitches: vi.fn().mockResolvedValue({ off: [], on: [] }),
    goToItems: vi.fn().mockResolvedValue([]),
    noteItemOpened: vi.fn().mockResolvedValue(undefined),
    glossary: vi.fn().mockResolvedValue([]),
    revealInFinder: vi.fn().mockResolvedValue(undefined),
    getUiState: vi.fn().mockResolvedValue(DEFAULT_UI),
    saveUiState: vi.fn().mockResolvedValue(undefined),
    itemDraft: vi.fn().mockImplementation(async (id: string) => editForm({ id })),
    checkDraft: vi.fn().mockResolvedValue(noErrors()),
    planItemEdit: vi.fn().mockResolvedValue(planView()),
    applyPlan: vi.fn().mockResolvedValue(undefined),
    discardPlan: vi.fn().mockResolvedValue(undefined),
    selectEnvironment: vi.fn().mockResolvedValue(undefined),
    newItemForm: vi.fn().mockImplementation(async () => newItemForm()),
    checkNewItem: vi.fn().mockImplementation(async () => operationCheck()),
    planNewItem: vi.fn().mockImplementation(async () => planView()),
    newFileForm: vi.fn().mockImplementation(async () => newFileForm()),
    checkNewFile: vi.fn().mockImplementation(async () => operationCheck()),
    planNewFile: vi.fn().mockImplementation(async () => planView()),
    transferForm: vi.fn().mockImplementation(async (operation: Operation, id: string) => transferForm({ operation, id })),
    checkTransfer: vi.fn().mockImplementation(async () => operationCheck()),
    planTransfer: vi.fn().mockImplementation(async () => planView()),
    applyOperation: vi.fn().mockImplementation(async () => landing()),
    planRemoval: vi.fn().mockImplementation(async () => planView()),
    planPluginRemoval: vi.fn().mockImplementation(async () => planView()),
    applyRemoval: vi.fn().mockImplementation(async () => "Move Skill Release notes to the Trash"),
    landingRow: vi.fn().mockImplementation(async () => landingRow()),
    fileHistory: vi.fn().mockResolvedValue([]),
    historyChanges: vi.fn().mockImplementation(async () => fileDiff()),
    planRevert: vi.fn().mockImplementation(async () => planView()),
    historyInfo: vi.fn().mockResolvedValue({ entries: 0, text: "No changes kept · the last 200, for 30 days" }),
    clearHistory: vi.fn().mockResolvedValue(undefined),
    reviewLayout: vi.fn().mockResolvedValue("inline"),
    setReviewLayout: vi.fn().mockResolvedValue(undefined),
    paneLayout: vi.fn().mockResolvedValue(PANE_LAYOUT),
    setPaneWidths: vi.fn().mockImplementation(async (widths: PaneWidths) => ({ ...PANE_LAYOUT, widths })),
    setUnsavedChanges: vi.fn().mockResolvedValue(undefined),
    on: vi.fn(async (event: string, handler: Handler) => {
      const handlers = byEvent.get(event) ?? new Set<Handler>();
      handlers.add(handler);
      byEvent.set(event, handlers);
      return () => handlers.delete(handler);
    }) as unknown as Api["on"],
    emit: (event, payload) => byEvent.get(event)?.forEach((handler) => handler(payload)),
  };
}
