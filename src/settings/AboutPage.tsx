import { AboutPage as BurrowAboutPage, DataFolderRow, LogFolderRow, settingsIndexRows } from "@burrow/ui";
import appIcon from "../../src-tauri/icons/128x128@2x.png";
import { useAppStatus } from "../queries/useAppStatus";
import { api } from "../api";
import { showDataFolder } from "./showDataFolder";
import { attempt } from "../lib/feedback";

export const ABOUT_ROWS = settingsIndexRows().about;

/** Settings → About: the icon, name and version, and the folders a bug report looks at. */
export function AboutPage() {
  const { data } = useAppStatus();
  return (
    <BurrowAboutPage name={data?.name ?? ""} version={data?.version ?? ""} icon={<img src={appIcon} alt="" />}>
      <DataFolderRow description="Claude Manager's settings." onShow={showDataFolder} />
      <LogFolderRow appName="Claude Manager" onOpen={() => void attempt(api.runCommand("app:logs"), "Could not open the log folder")} />
    </BurrowAboutPage>
  );
}
