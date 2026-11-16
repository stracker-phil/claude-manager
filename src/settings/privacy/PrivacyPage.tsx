import type { SettingsRow } from "../../registry/settingsPages";
import { Group, Row } from "../controls";
import { ShowDataFolder } from "../ShowDataFolder";

export const PRIVACY_ROWS: SettingsRow[] = [
  { id: "storage", title: "On this Mac", keywords: ["storage"] },
  { id: "kept-settings", title: "Settings", keywords: ["shortcuts", "appearance"] },
  { id: "kept-claude", title: "Claude Code's files", keywords: ["CLAUDE.md", "skills", "read"] },
  { id: "data-folder", title: "Data folder" },
  { id: "network", title: "Network" },
  { id: "no-network", title: "No network code", keywords: ["internet", "api", "tokens", "links"] },
];

/** Settings → Privacy & Data: what Claude Manager keeps where, and that it never reaches the network (ADR 0016). */
export function PrivacyPage() {
  return (
    <>
      <Group title="On this Mac" anchor="storage">
        <Row label="Settings" anchor="kept-settings" description="Your appearance and shortcuts, in Claude Manager’s data folder." />
        <Row label="Claude Code's files" anchor="kept-claude" description="Read where Claude Code keeps them; changed only through a change you review." />
        <Row label="Data folder" anchor="data-folder">
          <ShowDataFolder />
        </Row>
      </Group>
      <Group title="Network" anchor="network">
        <Row
          label="No network code"
          anchor="no-network"
          description="Claude Manager has no network code: costs are local estimates and nothing is sent anywhere; links open in your browser."
        />
      </Group>
    </>
  );
}
