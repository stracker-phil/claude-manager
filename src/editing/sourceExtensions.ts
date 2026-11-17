import { defaultKeymap, history, historyKeymap, redo, undo } from "@codemirror/commands";
import { foldKeymap } from "@codemirror/language";
import { search, searchKeymap } from "@codemirror/search";
import { EditorState, type Extension } from "@codemirror/state";
import { drawSelection, EditorView, keymap, type Command } from "@codemirror/view";
import type { SourceLanguage } from "../api";
import { markdownSyntax } from "./markdownSyntax";

const HISTORY_INPUTS: Record<string, Command> = { historyUndo: undo, historyRedo: redo };

/** Edit → Undo and Redo arrive as input events; they go to the editor's own history. */
const menuHistory = EditorView.domEventHandlers({
  beforeinput(event, view) {
    const command = HISTORY_INPUTS[event.inputType];
    if (!command) return false;
    event.preventDefault();
    return command(view);
  },
});

/** The find panel's words in the app's title case. */
const findPhrases = EditorState.phrases.of({
  next: "Next",
  previous: "Previous",
  all: "All",
  "match case": "Match Case",
  regexp: "Regular Expression",
  "by word": "Whole Words",
  replace: "Replace",
  "replace all": "Replace All",
  close: "Close",
});

/**
 * Plain source editing: every character stays as typed (classes and marks only, no widgets). No `indentWithTab`:
 * Tab moves the focus on. ⌘F opens the find panel in the editor, which keeps the key from the List menu's Find.
 */
export function sourceExtensions(language: SourceLanguage): Extension[] {
  return [
    history(),
    drawSelection(),
    EditorView.lineWrapping,
    search({ top: true }),
    findPhrases,
    menuHistory,
    keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap, ...foldKeymap]),
    ...(language === "markdown" ? [markdownSyntax] : []),
  ];
}
