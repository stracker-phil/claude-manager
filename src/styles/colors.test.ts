/// <reference types="node" />
import { join, resolve, sep } from "node:path";
import { PALETTE_TOKENS } from "@burrow/ui";
import { colorLiteralProblems, customProperties, paletteProblems, readSources } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const srcDir = resolve(process.cwd(), "src");
const palettesDir = join(srcDir, "styles", "palettes") + sep;

const paletteFiles = readSources(palettesDir, { extensions: [".css"] });
const scanned = readSources(srcDir, {
  skip: (path) => path.startsWith(palettesDir) || /\.test\.tsx?$/.test(path) || path.endsWith("types.gen.ts"),
});

const palette = (name: string) => {
  const file = paletteFiles.find(({ path }) => path.endsWith(`${sep}${name}`));
  if (!file) throw new Error(`no palette ${name}`);
  return file;
};

describe("color literals", () => {
  it("live only in the palette files", () => {
    expect(scanned.filter(({ path }) => path.endsWith(".css")).length).toBeGreaterThan(1);
    expect(scanned.length).toBeGreaterThan(5);
    expect(colorLiteralProblems(scanned)).toEqual([]);
  });

  it("allow the AccentColor keyword in accent.css, which takes the accent from macOS", () => {
    const accent = scanned.filter(({ path }) => path.endsWith(`${sep}accent.css`));

    expect(accent).toHaveLength(1);
    expect(accent[0].text).toContain("--accent: AccentColor");
    expect(colorLiteralProblems(accent)).toEqual([]);
  });
});

describe("palette files", () => {
  it("define the same custom properties in light and dark, with every token of Burrow's palette contract", () => {
    // The chrome is a subset by design; the app takes its accent from macOS, so it has no accent hues.
    const full = paletteFiles.filter(({ path }) => !path.endsWith(`${sep}chrome.css`));

    expect(full).toEqual(expect.arrayContaining([palette("light.css"), palette("dark.css")]));
    expect(paletteProblems(full, PALETTE_TOKENS)).toEqual([]);
  });

  it("let the chrome change only tokens the palettes define, since it builds on dark.css", () => {
    const chromeTokens = customProperties(palette("chrome.css").text);

    expect(chromeTokens.length).toBeGreaterThan(0);
    expect(customProperties(palette("light.css").text)).toEqual(expect.arrayContaining(chromeTokens));
  });
});
