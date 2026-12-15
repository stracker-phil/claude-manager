import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { MenuShortcut, UsageEvent } from "@burrow/ui";
import type {
  AppError,
  AppStatus,
  Appearance,
  Draft,
  DraftCheck,
  EditForm,
  Environment,
  EnvironmentChange,
  ErrorKind,
  FileDiff,
  GlossaryEntry,
  GoToItem,
  HistoryEntry,
  HistoryInfo,
  ItemDetail,
  Landing,
  LandingRow,
  LaunchEvent,
  LaunchOutcome,
  KeyHint,
  ListQuery,
  ListView,
  MenuCommand,
  NewFileForm,
  NewFileRequest,
  NewItemForm,
  PaneLayout,
  PaneWidths,
  NewItemHint,
  NewItemRequest,
  Operation,
  OperationCheck,
  Overview,
  PlanView,
  ProfileEntry,
  ProfileInfo,
  ProjectInfo,
  ReviewLayout,
  PreviewSwitches,
  ExportPreview,
  ExportRequest,
  SessionDetail,
  SessionList,
  SessionPreview,
  Settings,
  SidebarSelection,
  TerminalApp,
  TerminalInfo,
  TransferForm,
  TransferRequest,
  UiState,
} from "./types.gen";

export type {
  Align,
  AppError,
  AppErrorField,
  AppStatus,
  Appearance,
  Block,
  BreakdownCategory,
  BreakdownItem,
  Category,
  CategoryTotal,
  CommandLine,
  Cost,
  CostChange,
  DetailCost,
  DetailFacts,
  BodyCaption,
  Issue,
  ResetFile,
  Severity,
  SkillFile,
  WinnerLink,
  DiffCell,
  DiffLine,
  DiffRow,
  BarSegment,
  ContextPanel,
  ContextWindowChoice,
  CostRow,
  DonutSegment,
  Draft,
  DraftCheck,
  DraftField,
  DraftValue,
  EditForm,
  EnvItem,
  Environment,
  EnvironmentChange,
  ErrorKind,
  FieldError,
  FieldKind,
  FieldSpec,
  SourceLanguage,
  FileDiff,
  GlossaryEntry,
  GoToItem,
  HistoryEntry,
  HistoryInfo,
  Icon,
  ImportEntry,
  Inline,
  Insight,
  InsightKind,
  InsightTone,
  ItemDetail,
  KeyHint,
  ItemState,
  ItemType,
  Landing,
  LandingRow,
  LaunchEvent,
  LaunchOutcome,
  LineKind,
  Link,
  ListQuery,
  ListRow,
  ListSection,
  ListView,
  Load,
  MenuCommand,
  NewFileForm,
  NewFileRequest,
  NewItemForm,
  NewItemHint,
  NewItemRequest,
  Operation,
  OperationCheck,
  OutlineEntry,
  Overview,
  Pair,
  PaneLayout,
  PaneWidths,
  PlaceInfo,
  PlaceKind,
  PlaceRef,
  Places,
  PlanView,
  ProfileEntry,
  ProfileInfo,
  ProfileOrigin,
  ProjectInfo,
  Property,
  PropertyGroup,
  PropertyValue,
  PreviewBlock,
  PreviewLayer,
  PreviewLine,
  PreviewSegment,
  PreviewSwitches,
  ReviewLayout,
  RowTarget,
  SessionDetail,
  SessionFact,
  SessionList,
  SessionPreview,
  SessionRow,
  StartRow,
  TranscriptEntry,
  DetailLevel,
  ExportFormat,
  ExportPreview,
  ExportRequest,
  Redaction,
  Turn,
  TurnBlock,
  ScopeFact,
  ScopeSummary,
  Settings,
  SidebarGroup,
  WindowBar,
  SidebarMode,
  SidebarSelection,
  SourceText,
  TerminalApp,
  TerminalInfo,
  Totals,
  TransferForm,
  TransferRequest,
  TypeChoice,
  UiState,
  WidthLimits,
  WindowShare,
} from "./types.gen";
export type { MenuShortcut };

/** Every event Rust emits to the page (`src-tauri/src/events.rs`), with its payload. */
export type EventPayloads = {
  /** What a launch or the command line asks of the page; Rust holds them until the page calls `launchListen`. */
  launch: LaunchEvent;
  window_opened: null;
  /** A page command's id (`page:<id>` without the prefix), for the main window. */
  page_command: string;
  /** A Settings page or row id, for the Settings window. */
  open_settings: string;
  settings_changed: null;
  /** Another profile or project opened, Claude Code's files changed, or a reload. */
  environment_changed: EnvironmentChange;
  /** The session preview's switches changed (the view, the Preview menu or the palette). */
  preview_changed: null;
  /** An applied change was recorded in the history, or the history was cleared. */
  history_changed: null;
  /** A change was applied but couldn't be kept in the history; what went wrong. */
  history_failed: string;
  /** How Launch Claude Code went, for a toast. */
  claude_launched: LaunchOutcome;
};
export type EventName = keyof EventPayloads;

/** The page's whole contract with Rust; UI tests replace it with `createApiMock()`. */
export const api = {
  /** Opens an https link in the browser; anything else is refused. */
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  logError: (message: string) => invoke<void>("log_frontend_error", { message }),
  /** The page's `launch` listener is in place: Rust delivers what it held, then each launch event at once. */
  launchListen: () => invoke<void>("launch_listen"),
  /** Runs a command of the Rust bus by id (ADR 0008). */
  runCommand: (id: string) => invoke<void>("run_command", { id }),
  /** The enabled menu items for the palette, with their current keys. */
  menuCommands: () => invoke<MenuCommand[]>("menu_commands"),
  /** Every menu item's default and current key, for Settings → Shortcuts. */
  /** The status bar's key hints with their current keys. */
  statusHints: () => invoke<KeyHint[]>("status_hints"),
  menuShortcuts: () => invoke<MenuShortcut[]>("menu_shortcuts"),
  /** Takes the menu's keys off while a shortcut is being recorded. */
  pauseMenuKeys: (paused: boolean) => invoke<void>("pause_menu_keys", { paused }),
  appStatus: () => invoke<AppStatus>("app_status"),
  getSettings: () => invoke<Settings>("get_settings"),
  setAppearance: (appearance: Appearance) => invoke<void>("set_appearance", { appearance }),
  /** `null` leaves the command without a key. */
  setShortcut: (command: string, key: string | null) => invoke<void>("set_shortcut", { command, key }),
  /** Gives `command` the key `key`, taking it from the commands in `from`, in one step. */
  reassignShortcut: (command: string, key: string, from: string[]) => invoke<void>("reassign_shortcut", { command, key, from }),
  /** Back to the default key; the commands in `from`, which have it now, are left without one in the same step. */
  resetShortcut: (command: string, from: string[] = []) => invoke<void>("reset_shortcut", { command, from }),
  /** Claude Code's own share of every session, in tokens. */
  setCoreTokens: (tokens: number) => invoke<void>("set_core_tokens", { tokens }),
  /** The every-session total above which the status bar and the overview warn, in tokens. */
  setWarnAbove: (tokens: number) => invoke<void>("set_warn_above", { tokens }),
  /** The window (`200000`, `1000000`) a session gets when the session logs don't show it. */
  setContextWindow: (size: number) => invoke<void>("set_context_window", { size }),
  /** The terminal app Launch Claude Code opens. */
  setTerminal: (terminal: TerminalApp) => invoke<void>("set_terminal", { terminal }),
  /** Whether the usage log records; it starts or stops at once. */
  setRecordUsage: (on: boolean) => invoke<void>("set_record_usage", { on }),
  /** Hands one event the page saw to the usage log. */
  usageRecord: (event: UsageEvent) => invoke<void>("usage_record", { event }),
  /** Every terminal app Launch Claude Code can open, with whether it is installed. */
  listTerminals: () => invoke<TerminalInfo[]>("list_terminals"),
  /** Why Launch Claude Code is off (e.g. `claude` isn't installed); `null` while it can run. */
  launchUnavailable: () => invoke<string | null>("launch_unavailable"),
  /** The open environment: every item with its cost and state, the problems and the totals. */
  getEnvironment: () => invoke<Environment>("get_environment"),
  /** Opens the project folder at `path` in the open profile; `null` closes the project. */
  selectProject: (path: string | null) => invoke<void>("select_project", { path }),
  /** Opens the profile folder at `path`, keeping the project. */
  selectProfile: (path: string) => invoke<void>("select_profile", { path }),
  /** Opens a profile and a project (`null`: none) at once, to show what an operation put elsewhere. */
  selectEnvironment: (profile: string, project: string | null) => invoke<void>("select_environment", { profile, project }),
  /** Every profile, Default first. */
  listProfiles: () => invoke<ProfileInfo[]>("list_profiles"),
  /** The recent projects that still exist, most recent first, then the ones the open profile ran Claude Code in. */
  recentProjects: () => invoke<ProjectInfo[]>("recent_projects"),
  /** Every profile as Settings → Profiles lists it, with where it was found and whether Remove takes it off. */
  profileEntries: () => invoke<ProfileEntry[]>("profile_entries"),
  /** The folder panel; the chosen folder is listed as a profile from then on. */
  chooseProfileDir: () => invoke<void>("choose_profile_dir"),
  /** Takes an added or recently opened profile off the list. */
  removeProfileDir: (path: string) => invoke<void>("remove_profile_dir", { path }),
  /** Scans again, `claude mcp list` included. */
  reloadEnvironment: () => invoke<void>("reload_environment"),
  /** The sidebar's groups and the list's rows for a mode, a sidebar group, a search and the filter. */
  listView: (query: ListQuery) => invoke<ListView>("list_view", { query }),
  /** How the main window was left: sidebar, mode, selection, filter and sort. */
  /** The status bar's line about the selection: the shown row (`null`: none), else the sidebar's page or group. */
  selectionSummary: (query: ListQuery, sidebar: SidebarSelection, row: string | null) =>
    invoke<string>("selection_summary", { query, sidebar, row }),
  getUiState: () => invoke<UiState>("get_ui_state"),
  saveUiState: (ui: UiState) => invoke<void>("save_ui_state", { ui }),
  /** What the detail pane shows for a list row (an item, `file:<path>` or `import:<parent>:<path>`). */
  itemDetail: (id: string) => invoke<ItemDetail>("item_detail", { id }),
  /** Shows the file or folder of a list row in Finder. */
  revealInFinder: (id: string) => invoke<void>("reveal_in_finder", { id }),
  /** The environment overview: totals, windows, model, "Worth a look", the breakdown and the donut. */
  getOverview: () => invoke<Overview>("get_overview"),
  /** What a new session starts with, as the preview's switches are; nothing is written. Switching runs
   *  `preview:include:<key>` and `preview:reset` on the bus. */
  sessionPreview: () => invoke<SessionPreview>("session_preview"),
  /** The open project's past sessions from Claude Code's logs, newest first. */
  sessionList: () => invoke<SessionList>("session_list_view"),
  /** A past session to read, with what it started with and the context panel it had. */
  sessionDetail: (id: string) => invoke<SessionDetail>("session_detail_view", { id }),
  /** Starts Claude Code on a past session (`claude --resume`); its outcome also arrives as `claude_launched`. */
  resumeSession: (id: string) => invoke<string>("resume_session", { id }),
  /** What exporting a past session would save: the Markdown, or the console card the other formats look like. */
  sessionExportPreview: (request: ExportRequest) => invoke<ExportPreview>("session_export_preview", { request }),
  /** Asks where to save the export and writes it there; the path it went to, `null` when the panel was cancelled. */
  saveSessionExport: (request: ExportRequest) => invoke<string | null>("save_session_export", { request }),
  /** The sources the session preview leaves out and the plugins it turns on. */
  previewSwitches: () => invoke<PreviewSwitches>("preview_switches"),
  /** Every item of the open environment for Go To, the ones opened last first. */
  goToItems: () => invoke<GoToItem[]>("go_to_items"),
  /** Remembers that an item was opened, so Go To lists it first. */
  noteItemOpened: (id: string) => invoke<void>("note_item_opened", { id }),
  /** The terms the labels explain in their tooltips. */
  glossary: () => invoke<GlossaryEntry[]>("glossary"),
  /** What the editor starts from for a list row; `read_only` with the reason when it can't be edited. */
  itemDraft: (id: string) => invoke<EditForm>("item_draft", { id }),
  /** A draft's errors and its cost change; nothing is written. */
  checkDraft: (id: string, draft: Draft) => invoke<DraftCheck>("check_draft", { id, draft }),
  /** Plans saving a draft, made from the file the editor opened (`base`); the plan is held by id for the review. */
  planItemEdit: (id: string, draft: Draft, base: string) => invoke<PlanView>("plan_item_edit", { id, draft, base }),
  /** Applies a reviewed plan by id (ADR 0015). */
  applyPlan: (id: string) => invoke<void>("apply_plan", { id }),
  /** Drops a plan (Back to Editor). */
  discardPlan: (id: string) => invoke<void>("discard_plan", { id }),
  /** The New Item sheet, preselected from the selected row and the sidebar group. */
  newItemForm: (hint: NewItemHint) => invoke<NewItemForm>("new_item_form", { hint }),
  /** The file a new item would make and what blocks it; nothing is written. */
  checkNewItem: (request: NewItemRequest) => invoke<OperationCheck>("check_new_item", { request }),
  /** Plans a new item; held by id for the review. */
  planNewItem: (request: NewItemRequest) => invoke<PlanView>("plan_new_item", { request }),
  /** The New File sheet for the folder of a row. */
  newFileForm: (row: string) => invoke<NewFileForm>("new_file_form", { row }),
  checkNewFile: (request: NewFileRequest) => invoke<OperationCheck>("check_new_file", { request }),
  planNewFile: (request: NewFileRequest) => invoke<PlanView>("plan_new_file", { request }),
  /** The sheet of Duplicate, Move, Rename or Convert to Skill; `read_only` or `invalid` with the reason when it can't be done. */
  transferForm: (operation: Operation, id: string) => invoke<TransferForm>("transfer_form", { operation, id }),
  checkTransfer: (request: TransferRequest) => invoke<OperationCheck>("check_transfer", { request }),
  planTransfer: (request: TransferRequest) => invoke<PlanView>("plan_transfer", { request }),
  /** Plans removing the row's item (to the Trash, or its entry cut out of a JSON file); `read_only` or `invalid` with the reason when it can't go. */
  planRemoval: (id: string) => invoke<PlanView>("plan_removal", { id }),
  /** Plans uninstalling the plugin `name@marketplace` from the open profile. */
  planPluginRemoval: (pluginId: string) => invoke<PlanView>("plan_plugin_removal", { pluginId }),
  /** Applies a reviewed removal by id; the toast it shows. */
  applyRemoval: (id: string) => invoke<string>("apply_removal", { id }),
  /** Applies an operation's reviewed plan by id; where its result shows. */
  applyOperation: (id: string) => invoke<Landing>("apply_operation", { id }),
  /** The item (or file row) that shows the file at `path` in the open environment. */
  landingRow: (path: string) => invoke<LandingRow>("landing_row", { path }),
  /** The applied changes that touched the file at `path`, newest first. */
  fileHistory: (path: string) => invoke<HistoryEntry[]>("file_history", { path }),
  /** What the file at `path` held before the change `id`, compared with what it holds now. */
  historyChanges: (id: string, path: string) => invoke<FileDiff>("history_changes", { id, path }),
  /** Plans reverting the change `id`; held by id for the review, applied with `applyPlan`. */
  planRevert: (id: string) => invoke<PlanView>("plan_revert", { id }),
  /** How many changes the history keeps, and its limits. */
  historyInfo: () => invoke<HistoryInfo>("history_info"),
  clearHistory: () => invoke<void>("clear_history"),
  /** How the review shows a change, as it was left. */
  reviewLayout: () => invoke<ReviewLayout>("review_layout"),
  setReviewLayout: (layout: ReviewLayout) => invoke<void>("set_review_layout", { layout }),
  /** The sidebar's and the list's widths as they were left, with their limits. */
  paneLayout: () => invoke<PaneLayout>("pane_layout"),
  /** Remembers the pane widths; Rust brings each within its limits and returns them as saved. */
  setPaneWidths: (widths: PaneWidths) => invoke<PaneLayout>("set_pane_widths", { widths }),
  /** The page holds unsaved changes: closing the window or Open Project… asks the page first. */
  setUnsavedChanges: (unsaved: boolean) => invoke<void>("set_unsaved_changes", { unsaved }),
  on: <E extends EventName>(event: E, handler: (payload: EventPayloads[E]) => void): Promise<UnlistenFn> =>
    listen<EventPayloads[E]>(event, (e) => handler(e.payload)),
};

export type Api = typeof api;

const ERROR_KINDS: Record<ErrorKind, true> = {
  io: true,
  invalid: true,
  not_found: true,
  conflict: true,
  read_only: true,
  internal: true,
};

/** Any thrown value as an `AppError`; unknown kinds become `io`. */
export function toAppError(e: unknown): AppError {
  if (typeof e !== "object" || e === null || !("message" in e)) return { kind: "io", message: String(e) };
  if ("kind" in e && Object.hasOwn(ERROR_KINDS, String(e.kind))) return e as AppError;
  return { kind: "io", message: String(e.message) };
}
