import { describe, expect, it } from "vitest";
import { mainRoute, usageIdOf } from "./usageId";

describe("usageIdOf", () => {
  it.each([
    ["switch:/Users/example/acme", "switch"],
    ["switch:none", "switch"],
    ["goto:rule:/Users/example/acme/.claude/rules/style.md", "goto"],
    ["app:settings", "app:settings"],
    ["page:view.toggleSidebar", "page:view.toggleSidebar"],
  ])("records %j as %j", (id, expected) => {
    expect(usageIdOf(id)).toBe(expected);
  });
});

describe("mainRoute", () => {
  it("names the sessions page for the session preview, whatever the mode", () => {
    expect(mainRoute("sources", "sessionPreview")).toBe("sessions");
  });

  it("names the environment page for the environment", () => {
    expect(mainRoute("types", "environment")).toBe("environment");
  });

  it.each(["sources", "types", "files"])("names the list of the %s mode otherwise", (mode) => {
    expect(mainRoute(mode, "list")).toBe(`list/${mode}`);
  });
});
