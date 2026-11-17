import type { Category } from "../api";

/** The palette token each cost category is drawn in (`src/styles/palettes/`, ADR 0025). */
export const CATEGORY_COLOR: Record<Category, string> = {
  core: "var(--chart-core)",
  contextFiles: "var(--chart-context-files)",
  memory: "var(--chart-memory)",
  skills: "var(--chart-skills)",
  agents: "var(--chart-agents)",
  outputStyle: "var(--chart-output-style)",
  mcp: "var(--chart-mcp)",
};

/** Whether `category` fades because another one is focused. */
export function isFaded(category: Category, focus: Category | null): boolean {
  return focus !== null && focus !== category;
}

/** A small dot in a category's color, for legends and block titles. */
export function CategoryDot({ category }: { category: Category }) {
  return <span className="category-dot" style={{ background: CATEGORY_COLOR[category] }} aria-hidden />;
}
