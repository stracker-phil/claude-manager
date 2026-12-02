import { api, type Icon, type MenuCommand } from "../api";
import { commandOf, runMenuCommand } from "../commands/registry";
import { settingsPages, type SettingsPage } from "../registry/settingsPages";
import { attempt } from "../state/attempt";

/** A row of the palette. */
export interface PaletteCommand {
  id: string;
  label: string;
  /** Its menu, or Settings. */
  section: string;
  /** Searched with the label. */
  detail?: string;
  /** The key that runs it as well, in the page's notation (`Mod+Ctrl+S`). */
  binding?: string;
  /** A Settings page rather than a menu command; `>` leaves these out. */
  settings?: boolean;
  /** The icon Rust names for an item; commands show the command icon. */
  glyph?: Icon;
  /** Muted after the label: an item's slug, a project's folder. */
  note?: string;
  /** At the right instead of the section: an item's type and source. */
  meta?: string;
  /** The current choice, such as the open project. */
  checked?: boolean;
  run: () => void;
}

const PAGE_PREFIX = "page:";
export const SETTINGS_SECTION = "Settings";

/** A `page:<id>` item runs the page's command of that id here; any other item runs on the Rust bus. */
function fromMenu(item: MenuCommand): PaletteCommand | null {
  const base = {
    id: item.command,
    label: item.label.replace(/…$/, ""),
    section: item.menu,
    binding: item.key ?? undefined,
    checked: item.checked,
  };
  if (item.command.startsWith(PAGE_PREFIX)) {
    const id = item.command.slice(PAGE_PREFIX.length);
    const command = commandOf(id);
    if (!command || command.when?.() === false) return null;
    return { ...base, run: () => void runMenuCommand(id, { fromOverlay: true }) };
  }
  return { ...base, run: () => void attempt(api.runCommand(item.command), `Could not run “${base.label}”`) };
}

/** The rows a page is found by: not the Shortcuts page's, which are the commands the palette lists itself. */
const searchedRows = (page: SettingsPage) => (page.id === "shortcuts" ? [] : (page.rows ?? []));

/** Each Settings page opens at its own place; its rows are searched too ("socket" finds Status). */
function settingsCommands(): PaletteCommand[] {
  return settingsPages().map((page) => {
    const id = `app:settings:${page.id}`;
    return {
      id,
      label: `Settings: ${page.title}`,
      section: SETTINGS_SECTION,
      detail: [...(page.keywords ?? []), ...searchedRows(page).map((row) => row.title)].join(", ") || undefined,
      settings: true,
      run: () => void attempt(api.runCommand(id), "Could not open Settings"),
    };
  });
}

/** Everything the palette can run: the menus' enabled items, then the Settings pages. */
export function collectCommands(menu: MenuCommand[]): PaletteCommand[] {
  return [...menu.flatMap((item) => fromMenu(item) ?? []), ...settingsCommands()];
}
