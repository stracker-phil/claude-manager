import { bindingKeys } from "../commands/registry";
import { useShownRow } from "../detail/useShownRow";
import { useCurrentList } from "../list/useCurrentListView";
import { useSelectionSummary, useStatusHints } from "../queries/useStatusBar";
import { EnvironmentTotal } from "./EnvironmentTotal";

/** What the shown row, or else the sidebar's page or group, costs (ADR 0038). */
function SelectionSummary() {
  const { view, query, sidebar, restored } = useCurrentList();
  const row = useShownRow(view);
  const { data: summary } = useSelectionSummary(query, sidebar, row?.id ?? null, restored);
  return (
    <span className="status-bar__item status-bar__summary" title={summary || undefined}>
      {summary}
    </span>
  );
}

/** The main keys as key caps with their current binding. */
function KeyHints() {
  const { data: hints } = useStatusHints();
  if (!hints?.length) return null;
  return (
    <span className="status-bar__hints">
      {hints.map((hint) => {
        const keys = bindingKeys(hint.key);
        return (
          <span key={hint.command} className="status-hint">
            <span className="status-hint__keys" aria-hidden>
              {keys.map((key, index) => (
                <kbd key={index} className="key-cap">
                  {key}
                </kbd>
              ))}
            </span>
            <span className="visually-hidden">{keys.join("")} </span>
            {hint.label}
          </span>
        );
      })}
    </span>
  );
}

/** The status bar's content: the selection on the left, the every-session total and the key hints on the right. */
export function StatusBar() {
  return (
    <>
      <SelectionSummary />
      <EnvironmentTotal />
      <KeyHints />
    </>
  );
}
