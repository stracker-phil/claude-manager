import { toAppError, type CommandLine } from "../api";
import { useAppStatus } from "../queries/useAppStatus";
import type { SettingsRow } from "../registry/settingsPages";
import { CopyValue, Group, Row } from "./controls";

function commandLineText({ link, path }: CommandLine): string {
  switch (link) {
    case "installed":
      return `Installed at ${path}`;
    case "notInstalled":
      return `Not installed (${path})`;
    case "notApplicable":
      return "Not linked for debug builds";
    default:
      return link satisfies never;
  }
}

export const STATUS_ROWS: SettingsRow[] = [
  { id: "version", title: "Version" },
  { id: "build", title: "Build", keywords: ["debug", "release"] },
  { id: "data", title: "Data folder" },
  { id: "logs", title: "Log folder" },
  { id: "socket", title: "Socket", keywords: ["cli", "command line"] },
  { id: "cli", title: "Command", keywords: ["command line", "cli", "claude-manager"] },
];

/** Settings → Status: what this copy is and where it keeps its files; a click copies a value. */
export function StatusPage() {
  const { data, error } = useAppStatus();
  if (error && !data) {
    return (
      <p className="settings-empty" role="alert">
        Could not read the status: {toAppError(error).message}
      </p>
    );
  }
  if (!data) return null;
  return (
    <>
      <Group title={data.name}>
        <Row label="Version" anchor="version">
          <CopyValue label="Version" text={data.version} />
        </Row>
        <Row label="Build" anchor="build">
          <CopyValue label="Build" text={data.debug ? "Debug" : "Release"} />
        </Row>
      </Group>
      <Group title="Folders">
        <Row label="Data folder" description="Claude Manager's settings." anchor="data">
          <CopyValue label="Data folder" text={data.dataFolder} />
        </Row>
        <Row label="Log folder" anchor="logs">
          <CopyValue label="Log folder" text={data.logFolder} />
        </Row>
      </Group>
      <Group title="Command line">
        <Row label="Socket" description="The command line asks the running app through it." anchor="socket">
          <CopyValue label="Socket" text={data.socket} />
        </Row>
        <Row label="Command" description="Lets the shell and Launcher open projects here." anchor="cli">
          <CopyValue label="Command" text={commandLineText(data.commandLine)} />
        </Row>
      </Group>
    </>
  );
}
