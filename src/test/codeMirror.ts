import { EditorView } from "@codemirror/view";
import { act } from "@testing-library/react";

/** The CodeMirror view behind a rendered element (the textbox or anything inside the editor). */
export function viewOf(element: Element): EditorView {
  const view = EditorView.findFromDOM(element.closest<HTMLElement>(".cm-editor")!);
  if (!view) throw new Error("no CodeMirror editor around the element");
  return view;
}

/** Appends `text` at the end of the editor's document, as typing would. */
export function typeAtEnd(element: Element, text: string): void {
  const view = viewOf(element);
  act(() => {
    view.dispatch({ changes: { from: view.state.doc.length, insert: text }, userEvent: "input.type" });
  });
}

/** Replaces the whole document with `text`, as typing would. */
export function setText(element: Element, text: string): void {
  const view = viewOf(element);
  act(() => {
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text }, userEvent: "input.type" });
  });
}
