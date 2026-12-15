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

/** Mixes in OKLCH with the shorter hue arc; `shareB` is B's portion (0..1). A hue is missing where the chroma is ~0. */
function mixOklch(a: Rgb, b: Rgb, shareB: number): Rgb {
  const [la, ca, ha] = toOklch(a);
  const [lb, cb, hb] = toOklch(b);
  const EPS = 1e-4;
  let hue: number;
  if (ca < EPS && cb < EPS) hue = 0;
  else if (ca < EPS) hue = hb;
  else if (cb < EPS) hue = ha;
  else {
    let delta = hb - ha;
    if (delta > 180) delta -= 360;
    else if (delta < -180) delta += 360;
    hue = (ha + delta * shareB + 360) % 360;
  }
  return fromOklch([la + (lb - la) * shareB, ca + (cb - ca) * shareB, hue]);
}

/**
 * Resolves a palette's tokens to colors: hex, rgba(), var(--x), color-mix(in srgb, A P%, B) and
 * color-mix(in oklch, A, B P%). Mixing in srgb with `transparent` composites A at P% over the background.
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
    const oklch = value.match(/^color-mix\(in oklch,(.*)\)$/);
    if (oklch) {
      const [first, second] = splitArgs(oklch[1]);
      const parse = (arg: string) => {
        const m = arg.match(/^(.+?)(?:\s+([\d.]+)%)?$/)!;
        return { color: resolve(m[1], bg), share: m[2] === undefined ? undefined : +m[2] / 100 };
      };
      const a = parse(first);
      const b = parse(second);
      const shareB = b.share ?? (a.share === undefined ? 0.5 : 1 - a.share);
      return mixOklch(a.color, b.color, shareB);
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

describe("color-mix in oklch", () => {
  const mixed = (value: string) =>
    paletteColors(
      [":root {", "--a: #000000;", "--b: #ffffff;", "--red: #ff0000;", "--blue: #0000ff;", `--m: ${value};`, "}"].join("\n"),
    ).color("--m");

  it("keeps A at 0% and B at 100%", () => {
    expect(Math.min(...mixed("color-mix(in oklch, var(--a), var(--b) 100%)"))).toBeCloseTo(1, 3);
    expect(Math.max(...mixed("color-mix(in oklch, var(--a), var(--b) 0%)"))).toBeCloseTo(0, 3);
  });

  it("mixes black and white to the perceptual mid gray, lighter than the srgb mix", () => {
    const [r] = mixed("color-mix(in oklch, var(--a), var(--b))");
    expect(r).toBeCloseTo(0.389, 2);
  });

  it("takes B's share from the remainder when only A has a percentage", () => {
    expect(mixed("color-mix(in oklch, var(--a) 30%, var(--b))")).toEqual(mixed("color-mix(in oklch, var(--a), var(--b) 70%)"));
  });

  it("interpolates hue along the shorter arc", () => {
    const [r, g, b] = mixed("color-mix(in oklch, var(--red), var(--blue))");
    expect(r).toBeGreaterThan(g);
    expect(b).toBeGreaterThan(g);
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
