import { Annotation, EditorState, StateEffect, StateField, Transaction } from "@codemirror/state";
import { Decoration, EditorView, type DecorationSet } from "@codemirror/view";
import type { Severity, SourceLanguage } from "../api";
import { sourceExtensions } from "./sourceExtensions";

/** A span of the text Rust found an issue in, underlined in its severity's color. */
export interface IssueMark {
  from: number;
  to: number;
  severity: Severity;
}

const setMarks = StateEffect.define<IssueMark[]>();

/** The issue underlines: replaced by each check, moved along with edits in between. */
const issueMarks = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, tr) {
    let next = marks.map(tr.changes);
    for (const effect of tr.effects) {
      if (!effect.is(setMarks)) continue;
      const length = tr.state.doc.length;
      next = Decoration.set(
        effect.value
          .map((mark) => ({ ...mark, from: Math.min(mark.from, length), to: Math.min(mark.to, length) }))
          .filter((mark) => mark.from < mark.to)
          .map((mark) => Decoration.mark({ class: `cm-issue cm-issue--${mark.severity}` }).range(mark.from, mark.to)),
        true,
      );
    }
    return next;
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** Marks a change that came in from outside, so it isn't reported back as an edit. */
const fromOutside = Annotation.define<boolean>();

/** A CodeMirror view in `parent` showing `doc`; `onEdit` hears every change the owner makes. */
export function createSourceView(parent: HTMLElement, doc: string, language: SourceLanguage, onEdit: (text: string) => void): EditorView {
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc,
      extensions: [
        sourceExtensions(language),
        issueMarks,
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !update.transactions.some((tr) => tr.annotation(fromOutside))) {
            onEdit(update.state.doc.toString());
          }
        }),
      ],
    }),
  });
  view.scrollDOM.classList.add("scroller");
  return view;
}

/** Replaces the whole text, outside the undo history and without reporting it as an edit. */
export function replaceText(view: EditorView, text: string) {
  if (view.state.doc.toString() === text) return;
  view.dispatch({
    changes: { from: 0, to: view.state.doc.length, insert: text },
    annotations: [fromOutside.of(true), Transaction.addToHistory.of(false)],
  });
}

/** Underlines `marks`, replacing the previous ones. */
export function setIssueMarks(view: EditorView, marks: IssueMark[]) {
  view.dispatch({ effects: setMarks.of(marks) });
}

/** Selects `from`–`to`, scrolls it to the middle and focuses the editor. */
export function selectRange(view: EditorView, from: number, to: number) {
  const length = view.state.doc.length;
  const anchor = Math.min(from, length);
  view.dispatch({
    selection: { anchor, head: Math.min(Math.max(to, anchor), length) },
    effects: EditorView.scrollIntoView(anchor, { y: "center" }),
  });
  view.focus();
}
