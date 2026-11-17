import type { DiffCell, FileDiff, LineKind, ReviewLayout } from "../api";

const SIGNS: Record<LineKind, string> = { same: "", removed: "−", added: "+" };

/** A line's text; an empty line keeps its height. */
const lineText = (text: string) => text || " ";

/** The whole file as a diff: inline (one column, removed then added) or side by side (old left, new right). The
 *  first change carries `data-first-change`, where the review opens. */
export function DiffView({ file, layout }: { file: FileDiff; layout: ReviewLayout }) {
  return layout === "inline" ? <InlineDiff file={file} /> : <SideBySideDiff file={file} />;
}

function InlineDiff({ file }: { file: FileDiff }) {
  return (
    <table className="diff diff--inline" aria-label={`Changes to ${file.displayPath}`}>
      <tbody>
        {file.lines.map((line, index) => (
          <tr key={index} className={`diff__line diff__line--${line.kind}`} data-first-change={index === file.firstLine ? "" : undefined}>
            <td className="diff__number">{line.old ?? ""}</td>
            <td className="diff__number">{line.new ?? ""}</td>
            <td className="diff__sign" aria-label={line.kind === "same" ? undefined : line.kind}>
              {SIGNS[line.kind]}
            </td>
            <td className="diff__text">{lineText(line.text)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Side({ cell, side }: { cell: DiffCell | null; side: "removed" | "added" }) {
  const state = cell ? (cell.changed ? side : "same") : "empty";
  return (
    <>
      <td className={`diff__number diff__cell--${state}`}>{cell?.number ?? ""}</td>
      <td className={`diff__text diff__cell--${state}`}>{cell ? lineText(cell.text) : ""}</td>
    </>
  );
}

function SideBySideDiff({ file }: { file: FileDiff }) {
  return (
    <table className="diff diff--sides" aria-label={`Changes to ${file.displayPath}`}>
      <colgroup>
        <col className="diff__number-col" />
        <col />
        <col className="diff__number-col" />
        <col />
      </colgroup>
      <tbody>
        {file.rows.map((row, index) => (
          <tr key={index} className="diff__row" data-first-change={index === file.firstRow ? "" : undefined}>
            <Side cell={row.left} side="removed" />
            <Side cell={row.right} side="added" />
          </tr>
        ))}
      </tbody>
    </table>
  );
}
