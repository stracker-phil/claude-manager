import { selectedRow } from "../detail/actions";
import { confirmClose, confirmOpenProject, confirmSwitch, reviewDraft, startEditing } from "../editing/actions";
import { isEditing, useEditor } from "../editing/state";
import type { PageCommand } from "./registry";

const editingSelected = () => isEditing(useEditor.getState(), selectedRow()?.id);

/** The questions Rust asks; they run over an open sheet too. */
export const ASKS_OVER_LAYERS = new Set(["editor.confirmClose", "editor.confirmOpenProject", "editor.confirmSwitch"]);

/** The Item menu's editing commands (their keys are menu accelerators), and the questions Rust asks the page
 *  before the window closes or another environment opens with unsaved changes. */
export const EDIT_COMMANDS: PageCommand[] = [
  {
    id: "item.edit",
    title: "Edit",
    when: () => !!selectedRow() && !editingSelected(),
    run: () => {
      const row = selectedRow();
      if (row) void startEditing(row.id);
    },
  },
  { id: "item.save", title: "Save", when: editingSelected, run: reviewDraft },
  { id: "item.showChanges", title: "Show Changes", when: editingSelected, run: reviewDraft },
  { id: "editor.confirmClose", title: "Close Window", run: confirmClose },
  { id: "editor.confirmOpenProject", title: "Open Project…", run: confirmOpenProject },
  { id: "editor.confirmSwitch", title: "Switch Environment", run: confirmSwitch },
];
