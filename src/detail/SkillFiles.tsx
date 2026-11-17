import { FilePlus, FileText } from "lucide-react";
import type { SkillFile } from "../api";
import { goToItem } from "../navigation/travel";
import { openNewFile } from "../operations/actions";

/** A skill's other files; each selects its row in Files mode. New File in this skill opens the New File sheet on
 *  the skill's folder; it keeps its slot, off, for a skill the app can't write. */
export function SkillFiles({ files, newFileRow }: { files: SkillFile[]; newFileRow: string | null }) {
  return (
    <section className="detail-section" aria-label="Files in this skill">
      <div className="detail-section__head">
        <h3 className="detail-section__title">Files in this skill</h3>
        <button
          type="button"
          className="btn detail-section__action"
          disabled={!newFileRow}
          onClick={() => newFileRow && void openNewFile(newFileRow)}
        >
          <FilePlus size={13} aria-hidden />
          New File in this skill…
        </button>
      </div>
      {files.length === 0 ? (
        <p className="detail-section__empty">Only SKILL.md so far. Add references or scripts the skill can point Claude to.</p>
      ) : (
        <ul className="skill-files">
          {files.map((file) => (
            <li key={file.target.id}>
              <button type="button" className="skill-files__row" onClick={() => goToItem(file.target, "files")}>
                <FileText size={13} aria-hidden />
                <span className="skill-files__name">{file.label}</span>
                <span className="skill-files__size">{file.size}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
