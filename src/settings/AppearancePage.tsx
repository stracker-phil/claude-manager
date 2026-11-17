import { api, type Appearance } from "../api";
import { lookFor, type Look } from "../lib/theme";
import { useSettings } from "../queries/useSettings";
import type { SettingsRow } from "../registry/settingsPages";
import { attempt } from "../state/attempt";
import { Group, Row } from "./controls";

const MODES: { id: Appearance; label: string }[] = [
  { id: "default", label: "Default" },
  { id: "system", label: "Automatic" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

/** A miniature window in one look: the sidebar on the chrome beside the content panel. */
function MiniWindow({ look, className = "" }: { look: Look; className?: string }) {
  return (
    <span className={`scheme-look scheme-tile-window ${className}`} data-scheme={look.scheme} data-chrome={look.chrome}>
      <span className="scheme-tile-sidebar">
        <span className="scheme-tile-entry" />
      </span>
      <span className="scheme-tile-content">
        <span className="scheme-tile-block" />
      </span>
    </span>
  );
}

/** One tile per option, ringed when chosen; Automatic is split into its light and dark halves. */
function ModePicker({ value, onChange }: { value: Appearance | null; onChange: (mode: Appearance) => void }) {
  return (
    <div className="scheme-picker" role="group" aria-label="Mode">
      {MODES.map(({ id, label }) => (
        <button key={id} type="button" className="scheme-option" aria-pressed={value === id} onClick={() => onChange(id)}>
          <span className="scheme-tile" aria-hidden="true">
            <MiniWindow look={lookFor(id, false)} />
            {id === "system" && <MiniWindow look={lookFor(id, true)} className="scheme-tile-half" />}
          </span>
          {label}
        </button>
      ))}
    </div>
  );
}

export const APPEARANCE_ROWS: SettingsRow[] = [{ id: "mode", title: "Mode", keywords: ["default", "dark", "light", "automatic", "theme"] }];

export function AppearancePage() {
  const { data: settings } = useSettings();
  return (
    <Group>
      <Row label="Mode" description="Default puts a dark sidebar and toolbar beside light content; Automatic follows macOS. The accent color follows macOS." anchor="mode" stacked>
        <ModePicker value={settings?.appearance ?? null} onChange={(appearance) => void attempt(api.setAppearance(appearance), "Could not change the appearance")} />
      </Row>
    </Group>
  );
}
