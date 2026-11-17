import type { Icon } from "../api";
import { GlyphIcon } from "../lib/icons";

/** The line above the title: the type icon, then kind · source (· read-only or editing) · the path, which
 *  truncates first and shows in full in its tooltip. */
export function KindLine({ icon, kind, shortPath, path }: { icon?: Icon; kind: string; shortPath?: string | null; path?: string | null }) {
  return (
    <div className="detail-head__kind">
      {icon && <GlyphIcon icon={icon} size={14} />}
      <span className="detail-head__kind-text">{kind}</span>
      {shortPath && (
        <span className="detail-head__path" title={path ?? shortPath}>
          {shortPath}
        </span>
      )}
    </div>
  );
}
