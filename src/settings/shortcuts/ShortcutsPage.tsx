import { chordLabel, ShortcutsPage as BurrowShortcutsPage, type ShortcutGroup, type ShortcutItem } from "@burrow/ui";
import { api, toAppError } from "../../api";
import { hasCommandOrControl, storedBinding } from "../../commands/registry";
import { useMenuShortcuts } from "../../queries/useMenuShortcuts";
import { useSettings } from "../../queries/useSettings";
import { attempt } from "../../state/attempt";
import { groupRows, holdersOf, shortcutRows, type ShortcutRow } from "./rows";

const SAVE_FAILED = "Could not change the shortcut";

/** Saves a key for `row`, taking it from the commands in `takenFrom` the owner agreed to. Rust takes a key from one
 *  command per step, so any further holder is left without a key first. */
async function save(row: ShortcutRow, binding: string | null, takenFrom: string[]) {
  if (binding === null) return api.setShortcut(row.id, null);
  const [from, ...others] = takenFrom;
  for (const other of others) await api.setShortcut(other, null);
  if (storedBinding(binding) === storedBinding(row.defaultKey)) return api.resetShortcut(row.id, from);
  return from ? api.reassignShortcut(row.id, binding, from) : api.setShortcut(row.id, binding);
}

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
      onChange={(item, binding, takenFrom) => {
        const row = rowOf(item);
        if (row) void attempt(save(row, binding, takenFrom), SAVE_FAILED);
      }}
      onRecordingChange={(recording) => void attempt(api.pauseMenuKeys(recording), "Could not pause the menu's shortcuts")}
    />
  );
}
