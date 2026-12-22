import { chordLabel, ShortcutsPage as BurrowShortcutsPage, type ShortcutGroup, type ShortcutItem } from "@burrow/ui";
import { api, toAppError } from "../../api";
import { hasCommandOrControl } from "../../commands/registry";
import { useMenuShortcuts } from "../../queries/useMenuShortcuts";
import { useSettings } from "../../queries/useSettings";
import { groupRows, holdersOf, shortcutRows, type ShortcutRow } from "./rows";
import { attempt } from "../../lib/feedback";

const groupsOf = (rows: ShortcutRow[]): ShortcutGroup[] =>
  groupRows(rows).map((group) => ({
    id: group.title,
    title: group.title,
    rows: group.rows.map((row) => ({ id: row.id, title: row.title, description: row.detail, binding: row.key, defaultBinding: row.defaultKey })),
  }));

/** Each shortcut, grouped by where it works, changeable, removable or resettable (ADR 0033); a search narrows
 *  the rows. */
export function ShortcutsPage() {
  const { data: settings } = useSettings();
  const { data: menu, error } = useMenuShortcuts();
  if (error && !menu) {
    return (
      <p className="settings-empty" role="alert">
        Could not read the shortcuts: {toAppError(error).message}
      </p>
    );
  }
  if (!menu || !settings) return null;
  const rows = shortcutRows(menu, settings.shortcuts);
  const rowOf = (item: ShortcutItem) => rows.find((row) => row.id === item.id);
  return (
    <BurrowShortcutsPage
      groups={groupsOf(rows)}
      holders={(item, binding) => {
        const row = rowOf(item);
        return row ? holdersOf(rows, row, binding) : [];
      }}
      refuse={(item, binding) =>
        rowOf(item)?.scope === "menu" && !hasCommandOrControl(binding) ? `${chordLabel(binding)} can't be a menu shortcut: it needs ⌘ or ⌃.` : undefined
      }
      onChange={(edit) => void attempt(api.editShortcut(edit), "Could not change the shortcut")}
      onRecordingChange={(recording) => void attempt(api.pauseMenuKeys(recording), "Could not pause the menu's shortcuts")}
    />
  );
}
