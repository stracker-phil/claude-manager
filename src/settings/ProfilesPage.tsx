import { api, toAppError, type ProfileEntry } from "../api";
import { useProfileEntries } from "../queries/useEnvironment";
import type { SettingsRow } from "../registry/settingsPages";
import { attempt } from "../state/attempt";
import { Group, Row } from "@burrow/ui";

export const PROFILES_ROWS: SettingsRow[] = [
  { id: "profiles-list", title: "Profiles", keywords: ["claude config dir", "CLAUDE_CONFIG_DIR", "folder", "profile"] },
  { id: "add-profile", title: "Add Folder", keywords: ["add profile", "profile folder", "config folder"] },
];

function ProfileRow({ entry }: { entry: ProfileEntry }) {
  const { profile, note, removable } = entry;
  const remove = () => void attempt(api.removeProfileDir(profile.path), "Could not remove the profile");
  return (
    <Row label={profile.name} description={`${profile.displayPath} · ${note}`}>
      {removable && (
        <button type="button" className="btn" aria-label={`Remove ${profile.name}`} onClick={remove}>
          Remove
        </button>
      )}
    </Row>
  );
}

/** Settings → Profiles. */
export function ProfilesPage() {
  const { data: entries, error } = useProfileEntries();
  const add = () => void attempt(api.chooseProfileDir(), "Could not add the folder");
  if (error && !entries) {
    return (
      <p className="settings-empty" role="alert">
        Could not read the profiles: {toAppError(error).message}
      </p>
    );
  }
  return (
    <>
      <Group
        title="Profiles"
        anchor="profiles-list"
        description="Claude Code's config folders: ~/.claude, folders next to it named .claude-<name>, the CLAUDE_CONFIG_DIR Claude Manager was started with, and the folders you add."
      >
        {(entries ?? []).map((entry) => (
          <ProfileRow key={entry.profile.path} entry={entry} />
        ))}
      </Group>
      <Group>
        <Row label="Add Folder" anchor="add-profile" description="A profile in another place, e.g. one you start Claude Code with through CLAUDE_CONFIG_DIR.">
          <button type="button" className="btn" onClick={add}>
            Add Folder…
          </button>
        </Row>
      </Group>
    </>
  );
}
