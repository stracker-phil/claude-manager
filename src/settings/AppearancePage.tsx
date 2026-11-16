import { api, type Appearance } from "../api";
import { useSettings } from "../queries/useSettings";
import type { SettingsRow } from "../registry/settingsPages";
import { attempt } from "../state/attempt";
import { Group, Row } from "./controls";

const MODES: { id: Appearance; label: string }[] = [
  { id: "system", label: "Automatic" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

/** A miniature window in one palette: the sidebar beside the content panel. */
function MiniWindow({ scheme, className = "" }: { scheme: "light" | "dark"; className?: string }) {
  return (
    <span className={`scheme-look scheme-tile-window ${className}`} data-scheme={scheme}>
      <span className="scheme-tile-sidebar">
        <span className="scheme-tile-entry" />
      </span>
      <span className="scheme-tile-content">
        <span className="scheme-tile-block" />
      </span>
    </span>
  );
}

/** One tile per mode, ringed when chosen; Automatic is split into its light and dark halves. */
function ModePicker({ value, onChange }: { value: Appearance | null; onChange: (mode: Appearance) => void }) {
  return (
    <div className="scheme-picker" role="group" aria-label="Mode">
      {MODES.map(({ id, label }) => (
        <button key={id} type="button" className="scheme-option" aria-pressed={value === id} onClick={() => onChange(id)}>
          <span className="scheme-tile" aria-hidden="true">
            {id === "dark" ? <MiniWindow scheme="dark" /> : <MiniWindow scheme="light" />}
            {id === "system" && <MiniWindow scheme="dark" className="scheme-tile-half" />}
          </span>
          {label}
        </button>
      ))}
    </div>
  );
}

export const APPEARANCE_ROWS: SettingsRow[] = [{ id: "mode", title: "Mode", keywords: ["dark", "light", "automatic", "theme"] }];

/** Light, dark or following macOS (ADR 0026), for every Claude Manager window; the accent is macOS's. */
export function AppearancePage() {
  const { data: settings } = useSettings();
  return (
    <Group>
      <Row label="Mode" description="Light, dark, or Automatic, which follows macOS. The accent color follows macOS." anchor="mode" stacked>
        <ModePicker value={settings?.appearance ?? null} onChange={(appearance) => void attempt(api.setAppearance(appearance), "Could not change the appearance")} />
      </Row>
    </Group>
  );
}
