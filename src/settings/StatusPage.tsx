import { toAppError, type AppStatus, type CommandLine, type ResetFile } from "../api";
import { useAppStatus } from "../queries/useAppStatus";
import type { SettingsRow } from "../registry/settingsPages";
import { DiagnosticsGroups, type DiagnosticGroup, type DiagnosticRow } from "@burrow/ui";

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

/** A file of the owner's that was broken at launch: what started over and where the old copy is kept. */
function resetRow({ label, file, keptAs }: ResetFile): DiagnosticRow {
  return {
    label,
    description: `${file} couldn't be read, so Claude Manager started from the defaults. The old file is kept in the data folder as ${keptAs}.`,
    value: "Reset at launch",
    tone: "warning",
  };
}

/** The page's groups: what this copy is, its folders and the command line; each row is a search hit. */
function statusGroups(data: AppStatus): DiagnosticGroup[] {
  return [
    {
      title: data.name,
      rows: [
        { label: "Version", value: data.version, anchor: "version" },
        { label: "Build", value: data.debug ? "Debug" : "Release", anchor: "build" },
      ],
    },
    {
      title: "Folders",
      rows: [
        { label: "Data folder", description: "Claude Manager's settings.", value: data.dataFolder, anchor: "data" },
        { label: "Log folder", value: data.logFolder, anchor: "logs" },
        ...data.resetAtLaunch.map(resetRow),
      ],
    },
    {
      title: "Command line",
      rows: [
        { label: "Socket", description: "The command line asks the running app through it.", value: data.socket, anchor: "socket" },
        { label: "Command", description: "Lets the shell and Launcher open projects here.", value: commandLineText(data.commandLine), anchor: "cli" },
      ],
    },
  ];
}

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
  return <DiagnosticsGroups groups={statusGroups(data)} />;
}
