import { AboutPage as BurrowAboutPage, DataFolderRow, LogFolderRow } from "@burrow/ui";
import appIcon from "../../src-tauri/icons/128x128@2x.png";
import { useAppStatus } from "../queries/useAppStatus";
import type { SettingsRow } from "../registry/settingsPages";
import { api } from "../api";
import { attempt } from "../state/attempt";
import { showDataFolder } from "./showDataFolder";

export const ABOUT_ROWS: SettingsRow[] = [
  { id: "about-version", title: "Version" },
  { id: "about-data", title: "Data", keywords: ["data folder"] },
  { id: "about-logs", title: "Logs", keywords: ["log folder", "bug report"] },
];

/** Settings → About: the icon, name and version, and the folders a bug report looks at. */
export function AboutPage() {
  const { data } = useAppStatus();
  const name = data?.name ?? "";
  return (
    <BurrowAboutPage name={name} version={data?.version ?? ""} icon={<img src={appIcon} alt="" />}>
      <DataFolderRow description="Claude Manager's settings." onShow={showDataFolder} />
      <LogFolderRow appName="Claude Manager" onOpen={() => void attempt(api.runCommand("app:logs"), "Could not open the log folder")} />
    </BurrowAboutPage>
  );
}
