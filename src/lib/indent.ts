import type { CSSProperties } from "react";

/** Each level of nesting moves a row in by this much. */
const INDENT_PX = 16;

/** The `--depth-indent` a row at `depth` sets for its CSS. */
export function indentStyle(depth: number): CSSProperties {
  return { "--depth-indent": `${depth * INDENT_PX}px` } as CSSProperties;
}
