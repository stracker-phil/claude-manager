/// <reference types="node" />
import { join, resolve } from "node:path";
import { paletteColors, readSources, rgbToOklch } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const SCHEMES = ["light", "dark", "chrome"] as const;

const TYPE_TOKENS = [
  "--type-claude-md",
  "--type-rule",
  "--type-memory-note",
  "--type-skill",
  "--type-command",
  "--type-agent",
  "--type-output-style",
  "--type-mcp-server",
];

const paletteFiles = readSources(join(resolve(process.cwd(), "src"), "styles", "palettes"), { extensions: [".css"] });
const palette = (name: string) => {
  const file = paletteFiles.find(({ path }) => path.endsWith(`${name}.css`));
  if (!file) throw new Error(`no palette ${name}`);
  return file.text;
};

// The chrome builds on dark.css and changes some of its tokens; a token resolves to its first definition.
const sheets: Record<(typeof SCHEMES)[number], string> = {
  light: palette("light"),
  dark: palette("dark"),
  chrome: palette("chrome") + palette("dark"),
};

describe.each(SCHEMES)("%s palette contrast", (scheme) => {
  const ratio = paletteColors(sheets[scheme]);

  it.each(["--text", "--text-secondary", "--text-tertiary", "--text-muted", "--danger-text", "--link", "--accent-text"])(
    "%s reads at 4.5:1 on the panel",
    (fg) => {
      expect(ratio(fg, "--panel-bg")).toBeGreaterThanOrEqual(4.5);
    },
  );

  it.each([
    ["--selection-text", "--selection-bg"],
    ["--text-on-accent", "--accent"],
    ["--banner-info-text", "--banner-info-bg"],
    ["--banner-warn-text", "--banner-warn-bg"],
    ["--banner-error-text", "--banner-error-bg"],
    ["--tooltip-text", "--tooltip-bg"],
  ])("%s reads at 4.5:1 on %s", (fg, bg) => {
    expect(ratio(fg, bg)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["--text", "--text-secondary", "--text-muted"])("%s reads at 4.5:1 on the settings background", (fg) => {
    expect(ratio(fg, "--settings-bg")).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["--window-bg", "--sidebar-bg", "--panel-bg"])("--warning-text reads at 3:1 on %s", (bg) => {
    expect(ratio("--warning-text", bg)).toBeGreaterThanOrEqual(3);
  });

  describe.each(TYPE_TOKENS)("%s", (fg) => {
    it.each(["--window-bg", "--sidebar-bg", "--panel-bg", "--selection-bg"])("reads at 3:1 on %s", (bg) => {
      expect(ratio(fg, bg)).toBeGreaterThanOrEqual(3);
    });
  });

  describe("sidebar background", () => {
    it("is tinted, so it differs from the window background", () => {
      expect(ratio.color("--sidebar-bg")).not.toEqual(ratio.color("--window-bg"));
    });

    it("has the lightness of the window background", () => {
      const [sidebar] = rgbToOklch(ratio.color("--sidebar-bg"));
      const [window] = rgbToOklch(ratio.color("--window-bg"));
      expect(sidebar).toBeCloseTo(window, 2);
    });

    it("reads --text at 4.5:1", () => {
      expect(ratio("--text", "--sidebar-bg")).toBeGreaterThanOrEqual(4.5);
    });

    it.each(["--text-secondary", "--text-tertiary"])("reads %s at 3:1", (fg) => {
      expect(ratio(fg, "--sidebar-bg")).toBeGreaterThanOrEqual(3);
    });

    it("is the settings navigation background", () => {
      expect(ratio.color("--settings-nav-bg")).toEqual(ratio.color("--sidebar-bg"));
    });
  });

  describe.each(["--md-heading", "--md-code", "--md-link", "--md-meta", "--md-quote"])("%s", (fg) => {
    it.each(["--panel-bg", "--field"])("reads at 4.5:1 on %s", (bg) => {
      expect(ratio(fg, bg)).toBeGreaterThanOrEqual(4.5);
    });
  });
});
