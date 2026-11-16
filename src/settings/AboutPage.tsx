import appIcon from "../../src-tauri/icons/128x128@2x.png";
import { api } from "../api";
import { useAppStatus } from "../queries/useAppStatus";
import type { SettingsRow } from "../registry/settingsPages";
import { attempt } from "../state/attempt";
import { Group, Row, useScrollTarget } from "./controls";
import { ShowDataFolder } from "./ShowDataFolder";

export const ABOUT_ROWS: SettingsRow[] = [
  { id: "about-version", title: "Version" },
  { id: "about-data", title: "Data", keywords: ["data folder"] },
  { id: "about-logs", title: "Logs", keywords: ["log folder", "bug report"] },
];

/** Settings → About: the icon, name and version, and the folders a bug report looks at. */
export function AboutPage() {
  const { data } = useAppStatus();
  const headRef = useScrollTarget<HTMLDivElement>("about-version");
  return (
    <>
      <div ref={headRef} className="about-head" data-anchor="about-version">
        <img src={appIcon} alt="" />
        <h3>{data?.name ?? ""}</h3>
        <p>{data ? `Version ${data.version}` : ""}</p>
      </div>
      <Group>
        <Row label="Data" description="Claude Manager's settings." anchor="about-data">
          <ShowDataFolder />
        </Row>
        <Row label="Logs" description="What Claude Manager did and what went wrong, for a bug report." anchor="about-logs">
          <button type="button" className="btn" onClick={() => void attempt(api.runCommand("app:logs"), "Could not open the log folder")}>
            Open Log Folder
          </button>
        </Row>
      </Group>
    </>
  );
}
