import { AppearanceRow, type AppearanceOption } from "@burrow/ui";
import { api, type Appearance } from "../api";
import { useSettings } from "../queries/useSettings";
import type { SettingsRow } from "../registry/settingsPages";
import { attempt } from "../state/attempt";
import { Group } from "./controls";

/** Default (ADR 0039) first: its tile draws the `default` scheme, dark chrome beside light content. */
const MODES: AppearanceOption<Appearance>[] = [
  { id: "default", label: "Default" },
  { id: "system", label: "Automatic" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

export const APPEARANCE_ROWS: SettingsRow[] = [{ id: "mode", title: "Mode", keywords: ["default", "dark", "light", "automatic", "theme"] }];

export function AppearancePage() {
  const { data: settings } = useSettings();
  return (
    <Group>
      <AppearanceRow
        look="tiles"
        anchor="mode"
        description="Default puts a dark sidebar and toolbar beside light content; Automatic follows macOS. The accent color follows macOS."
        options={MODES}
        value={settings?.appearance ?? null}
        onChange={(appearance) => void attempt(api.setAppearance(appearance), "Could not change the appearance")}
      />
    </Group>
  );
}
