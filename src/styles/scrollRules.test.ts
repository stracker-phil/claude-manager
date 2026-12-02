/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { scrollRuleProblems } from "@burrow/ui";
import { describe, expect, it } from "vitest";

// Read from disk: Vitest blanks every CSS module unless CSS processing is on.
const srcDir = resolve(process.cwd(), "src");

const stylesheets: [string, string][] = readdirSync(srcDir, { recursive: true, encoding: "utf8" })
  .filter((rel: string) => rel.endsWith(".css"))
  .sort()
  .map((rel: string): [string, string] => [relative(process.cwd(), join(srcDir, rel)), readFileSync(join(srcDir, rel), "utf8")]);

describe("scroll rules", () => {
  it("find the app's stylesheets", () => {
    expect(stylesheets.length).toBeGreaterThan(1);
  });

  it.each(stylesheets)("%s sets overflow auto or scroll only through Burrow's .scroller classes", (file, css) => {
    expect(scrollRuleProblems(css, file)).toEqual([]);
  });
});
