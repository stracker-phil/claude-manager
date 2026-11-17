import type { ListRow, Operation } from "../api";
import { useList } from "../list/state";

/** Whether Rust offers `operation` on the row (Convert to Skill only on a legacy command); running it says why
 *  not when it can't be done. */
export const offers = (row: ListRow | null, operation: Operation) => !!row?.operations?.includes(operation);

/** New File starts from a folder row, or from the folder of a row with a file, in Files mode. */
export const takesNewFile = (row: ListRow | null) => useList.getState().mode === "files" && !!row?.path && row.kind !== "import";
