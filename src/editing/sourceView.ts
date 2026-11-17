import { Annotation, EditorState, Transaction } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { SourceLanguage } from "../api";
import { sourceExtensions } from "./sourceExtensions";

/** Marks a change that came in from outside, so it isn't reported back as an edit. */
const fromOutside = Annotation.define<boolean>();

/** A CodeMirror view in `parent` showing `doc`; `onEdit` hears every change the owner makes. */
export function createSourceView(parent: HTMLElement, doc: string, language: SourceLanguage, onEdit: (text: string) => void): EditorView {
  return new EditorView({
    parent,
    state: EditorState.create({
      doc,
      extensions: [
        sourceExtensions(language),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !update.transactions.some((tr) => tr.annotation(fromOutside))) {
            onEdit(update.state.doc.toString());
          }
        }),
      ],
    }),
  });
}

/** Replaces the whole text, outside the undo history and without reporting it as an edit. */
export function replaceText(view: EditorView, text: string) {
  if (view.state.doc.toString() === text) return;
  view.dispatch({
    changes: { from: 0, to: view.state.doc.length, insert: text },
    annotations: [fromOutside.of(true), Transaction.addToHistory.of(false)],
  });
}
