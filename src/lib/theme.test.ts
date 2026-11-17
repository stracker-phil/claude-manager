import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyInitialLook, lookFor, useAppearance, type Appearance } from "./theme";

const originalMatchMedia = window.matchMedia;

/** A matchMedia whose dark-mode query starts at `dark` and can be flipped like macOS does. */
function stubSystemScheme(dark: boolean) {
  let matches = dark;
  const handlers = new Set<() => void>();
  window.matchMedia = vi.fn((query: string) => ({
    get matches() {
      return matches;
    },
    media: query,
    addEventListener: (_: string, handler: () => void) => handlers.add(handler),
    removeEventListener: (_: string, handler: () => void) => handlers.delete(handler),
  })) as unknown as typeof window.matchMedia;
  return {
    set(next: boolean) {
      matches = next;
      act(() => handlers.forEach((h) => h()));
    },
  };
}

const scheme = () => document.documentElement.dataset.scheme;
const chrome = () => document.documentElement.dataset.chrome;

beforeEach(() => {
  delete document.documentElement.dataset.scheme;
  delete document.documentElement.dataset.chrome;
});

afterEach(() => {
  window.matchMedia = originalMatchMedia;
});

describe("lookFor", () => {
  it.each([false, true])("gives Default light content with dark chrome when system dark = %s", (systemDark) => {
    expect(lookFor("default", systemDark)).toEqual({ scheme: "light", chrome: "dark" });
  });

  it.each<[Appearance, boolean, "light" | "dark"]>([
    ["system", false, "light"],
    ["system", true, "dark"],
    ["light", true, "light"],
    ["dark", false, "dark"],
  ])("with %s appearance and system dark = %s gives %s for content and chrome", (appearance, systemDark, expected) => {
    expect(lookFor(appearance, systemDark)).toEqual({ scheme: expected, chrome: expected });
  });
});

describe("applyInitialLook", () => {
  it.each([false, true])("sets light content with dark chrome on the root element when system dark = %s", (dark) => {
    stubSystemScheme(dark);

    applyInitialLook();

    expect(scheme()).toBe("light");
    expect(chrome()).toBe("dark");
  });
});

describe("useAppearance", () => {
  it("applies the scheme of a fixed appearance", () => {
    stubSystemScheme(false);

    renderHook(() => useAppearance("dark"));

    expect(scheme()).toBe("dark");
  });

  it("applies the Default look when no appearance is given, whatever macOS shows", () => {
    stubSystemScheme(true);

    renderHook(() => useAppearance());

    expect(scheme()).toBe("light");
    expect(chrome()).toBe("dark");
  });

  it("applies the same scheme to content and chrome for Light and Dark", () => {
    stubSystemScheme(false);
    const { rerender } = renderHook(({ appearance }) => useAppearance(appearance), { initialProps: { appearance: "dark" as Appearance } });
    expect([scheme(), chrome()]).toEqual(["dark", "dark"]);

    rerender({ appearance: "light" });

    expect([scheme(), chrome()]).toEqual(["light", "light"]);
  });

  it("ignores a macOS change while the appearance is Default", () => {
    const system = stubSystemScheme(false);
    renderHook(() => useAppearance("default"));

    system.set(true);

    expect([scheme(), chrome()]).toEqual(["light", "dark"]);
  });

  it("follows macOS while the appearance is Automatic", () => {
    const system = stubSystemScheme(false);
    renderHook(() => useAppearance("system"));
    expect(scheme()).toBe("light");

    system.set(true);
    expect(scheme()).toBe("dark");

    system.set(false);
    expect(scheme()).toBe("light");
  });

  it("switches the scheme when the appearance changes", () => {
    stubSystemScheme(false);
    const { rerender } = renderHook(({ appearance }) => useAppearance(appearance), { initialProps: { appearance: "light" as Appearance } });

    rerender({ appearance: "dark" });

    expect(scheme()).toBe("dark");
  });

  it.each<[Appearance, string]>([
    ["light", "light"],
    ["dark", "dark"],
  ])("ignores a macOS change while the appearance is %s", (appearance, expected) => {
    const system = stubSystemScheme(appearance === "light");
    renderHook(() => useAppearance(appearance));
    expect(scheme()).toBe(expected);

    system.set(appearance !== "light");

    expect(scheme()).toBe(expected);
  });
});
