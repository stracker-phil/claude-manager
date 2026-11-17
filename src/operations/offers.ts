import type { ListRow, Operation } from "../api";

/** Whether Rust offers `operation` on the row (Convert to Skill only on a legacy command); running it says why
 *  not when it can't be done. */
export const offers = (row: ListRow | null, operation: Operation) => !!row?.operations?.includes(operation);

/** New File starts from a folder or file row Rust marks for it (one of the owner's, in Files mode). */
export const takesNewFile = (row: ListRow | null) => !!row?.newFile;
