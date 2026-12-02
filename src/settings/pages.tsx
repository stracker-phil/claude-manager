import { Activity, Info, Keyboard, ShieldCheck, SquareTerminal, SunMoon, UsersRound } from "lucide-react";
import { api, toAppError, type MenuShortcut } from "../api";
import { registerSettingsPage } from "../registry/settingsPages";
import { ABOUT_ROWS, AboutPage } from "./AboutPage";
import { APPEARANCE_ROWS, AppearancePage } from "./AppearancePage";
import { CLAUDE_CODE_ROWS, ClaudeCodePage } from "./ClaudeCodePage";
import { PRIVACY_ROWS, PrivacyPage } from "./privacy/PrivacyPage";
import { PROFILES_ROWS, ProfilesPage } from "./ProfilesPage";
import { rowAnchor, shortcutRows } from "./shortcuts/rows";
import { ShortcutsPage } from "./shortcuts/ShortcutsPage";
import { STATUS_ROWS, StatusPage } from "./StatusPage";

/** Registered again once the menu's items arrive, so the search finds every command by its title. */
function registerShortcutsPage(menu: MenuShortcut[]) {
  registerSettingsPage({
    id: "shortcuts",
    title: "Shortcuts",
    group: "App",
    intro: "The key for each command. Click a key to record a new one.",
    icon: <Keyboard size={14} />,
    order: 6,
    keywords: ["keys", "keyboard"],
    rows: shortcutRows(menu, {}).map((row) => ({ id: rowAnchor(row.id), title: row.title })),
    component: ShortcutsPage,
  });
}

/** The generic pages (ADR 0034); ids are what `app:settings:<page>` names. */
export function registerCoreSettingsPages() {
  registerSettingsPage({
    id: "claude-code",
    title: "Claude Code",
    group: "App",
    intro: "How Claude Manager starts Claude Code and estimates its share.",
    icon: <SquareTerminal size={14} />,
    order: 2,
    keywords: ["terminal", "launch", "core", "budget", "warning"],
    rows: CLAUDE_CODE_ROWS,
    component: ClaudeCodePage,
  });
  registerSettingsPage({
    id: "profiles",
    title: "Profiles",
    group: "App",
    intro: "The Claude Code config folders the profile pop-up offers.",
    icon: <UsersRound size={14} />,
    order: 3,
    keywords: ["profile", "CLAUDE_CONFIG_DIR", "config folder", "accounts"],
    rows: PROFILES_ROWS,
    component: ProfilesPage,
  });
  registerSettingsPage({
    id: "appearance",
    title: "Appearance",
    group: "App",
    intro: "How every Claude Manager window looks.",
    icon: <SunMoon size={14} />,
    order: 4,
    keywords: ["look"],
    rows: APPEARANCE_ROWS,
    component: AppearancePage,
  });
  registerShortcutsPage([]);
  // The page itself shows a failed read; the search keeps the page without the menu's rows.
  void api
    .menuShortcuts()
    .then(registerShortcutsPage)
    .catch((e: unknown) => api.logError(`Reading the menu's shortcuts failed: ${toAppError(e).message}`))
    .catch(() => undefined);
  registerSettingsPage({
    id: "status",
    title: "Status",
    group: "System",
    intro: "What this copy of Claude Manager is and where it keeps its files.",
    icon: <Activity size={14} />,
    order: 10,
    keywords: ["diagnostics"],
    rows: STATUS_ROWS,
    component: StatusPage,
  });
  registerSettingsPage({
    id: "privacy",
    title: "Privacy & Data",
    group: "System",
    intro: "What Claude Manager keeps, and where.",
    icon: <ShieldCheck size={14} />,
    order: 15,
    keywords: ["data"],
    rows: PRIVACY_ROWS,
    component: PrivacyPage,
  });
  registerSettingsPage({
    id: "about",
    title: "About",
    group: "System",
    icon: <Info size={14} />,
    order: 20,
    keywords: ["version"],
    rows: ABOUT_ROWS,
    component: AboutPage,
  });
}
