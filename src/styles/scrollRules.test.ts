import { readSources, scrollRuleProblemsIn } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const stylesheets = readSources("src", { extensions: [".css"] });

describe("scroll rules", () => {
  it("find the app's stylesheets", () => {
    expect(stylesheets.length).toBeGreaterThan(1);
  });

  it.each(stylesheets)("$path sets overflow auto or scroll only through Burrow's .scroller classes", (stylesheet) => {
    expect(scrollRuleProblemsIn([stylesheet])).toEqual([]);
  });
});
