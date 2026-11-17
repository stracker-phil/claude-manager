import type { Block } from "../api";

interface Open {
  level: number;
  id: string;
}

/** Walks the top-level blocks with the headings each one sits under, innermost last. */
function walk(blocks: Block[], visit: (block: Block, above: Open[]) => void) {
  const open: Open[] = [];
  for (const block of blocks) {
    if (block.kind === "heading") {
      while (open.length > 0 && open[open.length - 1].level >= block.level) open.pop();
      visit(block, open);
      open.push({ level: block.level, id: block.id });
    } else {
      visit(block, open);
    }
  }
}

/** Whether each top-level block is folded away: a folded heading hides everything up to the next heading of its
 *  level or above, the headings in between included. */
export function hiddenBlocks(blocks: Block[], folded: Record<string, true> | undefined): boolean[] {
  const hidden: boolean[] = [];
  walk(blocks, (_, above) => hidden.push(!!folded && above.some((heading) => folded[heading.id])));
  return hidden;
}

/** The headings above the heading `id`, which hide it while folded. */
export function headingsAbove(blocks: Block[], id: string): string[] {
  let found: string[] = [];
  walk(blocks, (block, above) => {
    if (block.kind === "heading" && block.id === id) found = above.map((heading) => heading.id);
  });
  return found;
}

/** A heading's element id in the page. */
export const headingElementId = (id: string) => `heading-${id}`;
