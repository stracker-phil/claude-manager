import { Group, Row, Switch } from "@burrow/ui";
import { api } from "../../api";
import { attempt } from "../../lib/feedback";
import { useSettings } from "../../queries/useSettings";

/** The usage log: on by default, kept on this Mac for a year (ADR 0051). */
export function UsageGroup() {
  const { data: settings } = useSettings();
  const setRecording = (on: boolean) => void attempt(api.setRecordUsage(on), "Could not save the setting");
  return (
    <Group title="Usage" anchor="usage" description="Which commands, pages and windows you use, and when; never a project, a file or what it says.">
      <Switch label="Record usage" anchor="record-usage" description="Kept on this Mac for 12 months, one file a month." checked={settings?.recordUsage ?? true} disabled={!settings} onChange={setRecording} />
      <Row label="Usage log" anchor="usage-log">
        <button type="button" className="btn" onClick={() => void attempt(api.runCommand("app:usageLog"), "Could not show the usage log")}>
          Show Usage Log
        </button>
      </Row>
    </Group>
  );
}
