import { describe, expect, it } from "vitest";
import { groupTerm, tooltip } from "./glossary";

describe("groupTerm", () => {
  it.each(["sources", "files"] as const)("names the source of a group in %s mode", (mode) => {
    expect(groupTerm(mode, "user")).toBe("source:user");
  });

  it.each(["sources", "files"] as const)("names every plugin's group the plugin term in %s mode", (mode) => {
    expect(groupTerm(mode, "plugin:acme-tools")).toBe("source:plugin");
  });

  it("names no term for a group in Types mode", () => {
    expect(groupTerm("types", "skill")).toBeNull();
  });
});

describe("tooltip", () => {
  it("puts each part on its own line", () => {
    expect(tooltip("northwind-notes", "A source is where items come from.")).toBe("northwind-notes\nA source is where items come from.");
  });

  it("leaves out missing and empty parts", () => {
    expect(tooltip(null, "Only this", undefined, "")).toBe("Only this");
  });

  it("is undefined when no part has text", () => {
    expect(tooltip(null, undefined, "")).toBeUndefined();
  });
});
