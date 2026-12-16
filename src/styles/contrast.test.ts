/// <reference types="node" />
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { contrastRatio, hexToRgb, over, type Rgb } from "@burrow/ui";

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

const palette = (name: string) => readFileSync(join(resolve(process.cwd(), "src"), "styles", "palettes", `${name}.css`), "utf8");

// The chrome builds on dark.css and changes some of its tokens; a token resolves to its first definition.
const sheets: Record<(typeof SCHEMES)[number], string> = {
  light: palette("light"),
  dark: palette("dark"),
  chrome: palette("chrome") + palette("dark"),
};

describe("contrastRatio", () => {
  it("is 21 for black on white and 1 for identical colors", () => {
    expect(contrastRatio(hexToRgb("#000000"), hexToRgb("#ffffff"))).toBeCloseTo(21, 5);
    expect(contrastRatio(hexToRgb("#777777"), hexToRgb("#777777"))).toBe(1);
  });
});

/** Splits `a, b(c, d), e` at the commas outside parentheses. */
function splitArgs(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "(") depth++;
    else if (text[i] === ")") depth--;
    else if (text[i] === "," && depth === 0) {
      parts.push(text.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((p) => p.trim());
}

const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const fromLinear = (c: number) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);

/** sRGB (0..1) to OKLCH `[L, C, hue in degrees]`. */
function toOklch([r, g, b]: Rgb): [number, number, number] {
  const [lr, lg, lb] = [toLinear(r), toLinear(g), toLinear(b)];
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [L, Math.hypot(a, bb), ((Math.atan2(bb, a) * 180) / Math.PI + 360) % 360];
}

/** OKLCH back to sRGB (0..1), clamped to the gamut. */
function fromOklch([L, C, h]: [number, number, number]): Rgb {
  const a = C * Math.cos((h * Math.PI) / 180);
  const b = C * Math.sin((h * Math.PI) / 180);
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const linear = [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
  const [r, g, bl] = linear.map((c) => Math.min(1, Math.max(0, fromLinear(Math.min(1, Math.max(0, c))))));
  return [r, g, bl];
}

/**
 * Resolves a palette's tokens to colors: hex, rgba(), var(--x), color-mix(in srgb, A P%, B) and
 * oklch(from X L calc(c * P) h). Mixing in srgb with `transparent` composites A at P% over the background.
 * The result is a contrast function with the resolver as `.color`.
 */
function paletteColors(css: string) {
  function token(name: string): string {
    const m = css.match(new RegExp(`^\\s*${name}:\\s*([^;]+);`, "m"));
    if (!m) throw new Error(`missing token ${name}`);
    return m[1].trim();
  }

  function resolve(value: string, bg?: Rgb): Rgb {
    if (value.startsWith("#")) return hexToRgb(value);
    const variable = value.match(/^var\((--[\w-]+)\)$/);
    if (variable) return resolve(token(variable[1]), bg);
    const rgba = value.match(/^rgba\(\s*(\d+),\s*(\d+),\s*(\d+),\s*([\d.]+)\)$/);
    if (rgba && bg) return over([+rgba[1] / 255, +rgba[2] / 255, +rgba[3] / 255], +rgba[4], bg);
    const relative = value.match(/^oklch\(from\s+(.+?)\s+([\d.]+)\s+calc\(c\s*\*\s*([\d.]+)\)\s+h\)$/);
    if (relative) {
      const [, chroma, hue] = toOklch(resolve(relative[1], bg));
      return fromOklch([+relative[2], chroma * +relative[3], hue]);
    }
    const mix = value.match(/^color-mix\(in srgb,(.*)\)$/);
    if (mix) {
      const [first, second] = splitArgs(mix[1]);
      const share = first.match(/^(.+?)\s+([\d.]+)%$/);
      if (share && second) {
        const alpha = +share[2] / 100;
        if (second === "transparent") {
          if (!bg) throw new Error(`cannot resolve ${value} without a background`);
          return over(resolve(share[1], bg), alpha, bg);
        }
        return over(resolve(share[1], bg), alpha, resolve(second, bg));
      }
    }
    throw new Error(`cannot resolve ${value}`);
  }

  const color = (name: string, bg?: Rgb): Rgb => resolve(token(name), bg);

  const ratio = (fg: string, bg: string) => {
    const background = color(bg);
    return contrastRatio(color(fg, background), background);
  };
  return Object.assign(ratio, { color });
}

describe("relative oklch color", () => {
  const resolved = (value: string) =>
    paletteColors([":root {", "--red: #ff0000;", "--teal: #008080;", `--m: ${value};`, "}"].join("\n")).color("--m");

  it("takes the lightness it is given", () => {
    const [L] = toOklch(resolved("oklch(from var(--red) 0.6 calc(c * 0.5) h)"));
    expect(L).toBeCloseTo(0.6, 2);
  });

  it("scales the source chroma", () => {
    const [, source] = toOklch(resolved("oklch(from var(--teal) 0.6 calc(c * 1) h)"));
    const [, half] = toOklch(resolved("oklch(from var(--teal) 0.6 calc(c * 0.5) h)"));
    expect(half).toBeCloseTo(source * 0.5, 2);
  });

  it("keeps the source hue", () => {
    const [, , source] = toOklch(resolved("#008080"));
    const [, , tinted] = toOklch(resolved("oklch(from var(--teal) 0.6 calc(c * 0.3) h)"));
    expect(tinted).toBeCloseTo(source, 0);
  });

  it("gives a grey at that lightness for a factor of 0", () => {
    const [r, g, b] = resolved("oklch(from var(--red) 0.6 calc(c * 0) h)");
    expect(r).toBeCloseTo(g, 3);
    expect(g).toBeCloseTo(b, 3);
    expect(toOklch([r, g, b])[0]).toBeCloseTo(0.6, 2);
  });
});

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
      const [sidebar] = toOklch(ratio.color("--sidebar-bg"));
      const [window] = toOklch(ratio.color("--window-bg"));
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
