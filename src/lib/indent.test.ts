import { describe, expect, it } from "vitest";
import { indentStyle } from "./indent";

const pixels = (depth: number) => parseInt((indentStyle(depth) as Record<string, string>)["--depth-indent"]);

describe("indentStyle", () => {
  it("sets no indent at depth 0", () => {
    expect(pixels(0)).toBe(0);
  });

  it("moves each level in by the same step", () => {
    expect(pixels(1)).toBeGreaterThan(0);
    expect(pixels(3)).toBe(pixels(1) * 3);
  });
});
