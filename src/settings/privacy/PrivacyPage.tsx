import { useHistoryInfo } from "../../queries/useHistory";
import type { SettingsRow } from "../../registry/settingsPages";
import { DataFolderRow, Group, Row } from "@burrow/ui";
import { showDataFolder } from "../showDataFolder";
import { ClearHistory } from "./ClearHistory";
import { UsageGroup } from "./UsageGroup";

export const PRIVACY_ROWS: SettingsRow[] = [
  { id: "storage", title: "On this Mac", keywords: ["storage"] },
  { id: "kept-settings", title: "Settings", keywords: ["shortcuts", "appearance"] },
  { id: "kept-claude", title: "Claude Code's files", keywords: ["CLAUDE.md", "skills", "read"] },
  { id: "history", title: "History", keywords: ["revert", "undo", "clear history", "changes"] },
  { id: "data-folder", title: "Data folder" },
  { id: "usage", title: "Usage" },
  { id: "record-usage", title: "Record usage", keywords: ["usage log", "statistics", "commands"] },
  { id: "usage-log", title: "Usage log", keywords: ["show usage log"] },
  { id: "network", title: "Network" },
  { id: "no-network", title: "No network code", keywords: ["internet", "api", "tokens", "links"] },
];

/** Settings → Privacy & Data: what Claude Manager keeps where, and that it never reaches the network (ADR 0016). */
export function PrivacyPage() {
  const { data: history } = useHistoryInfo();
  return (
    <>
      <Group title="On this Mac" anchor="storage">
        <Row label="Settings" anchor="kept-settings" description="Your appearance, shortcuts, terminal and Claude Code’s core share, in Claude Manager’s data folder." />
        <Row label="Claude Code's files" anchor="kept-claude" description="Read where Claude Code keeps them; changed only through a change you review." />
        <Row
          label="History"
          anchor="history"
          description={
            <>
              What each change you apply replaced, in the data folder, so you can revert it.
              {history && <> {history.text}.</>}
            </>
          }
        >
          <ClearHistory disabled={!history || history.entries === 0} />
        </Row>
        <DataFolderRow anchor="data-folder" texts={{ data: "Data folder" }} onShow={showDataFolder} />
      </Group>
      <UsageGroup />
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
