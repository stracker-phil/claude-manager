import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyInitialLook, useAppearance, type Appearance } from "./theme";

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

beforeEach(() => {
  localStorage.clear();
  delete document.documentElement.dataset.scheme;
  delete document.documentElement.dataset.accent;
  delete document.documentElement.dataset.chrome;
});

afterEach(() => {
  window.matchMedia = originalMatchMedia;
});

describe("applyInitialLook", () => {
  it.each([false, true])("sets the default scheme on the root element when system dark = %s", (dark) => {
    stubSystemScheme(dark);

    applyInitialLook();

    expect(scheme()).toBe("default");
  });

  it("sets the accent to follow macOS", () => {
    stubSystemScheme(false);

    applyInitialLook();

    expect(document.documentElement.dataset.accent).toBe("system");
  });

  it("paints the appearance the last window loaded", () => {
    stubSystemScheme(false);
    renderHook(() => useAppearance("dark")).unmount();
    delete document.documentElement.dataset.scheme;

    applyInitialLook();

    expect(scheme()).toBe("dark");
  });

  it("leaves no separate chrome attribute", () => {
    stubSystemScheme(false);

    applyInitialLook();

    expect(document.documentElement.dataset.chrome).toBeUndefined();
  });
});

describe("useAppearance", () => {
  it("applies the scheme of a fixed appearance", () => {
    stubSystemScheme(false);

    renderHook(() => useAppearance("dark"));

    expect(scheme()).toBe("dark");
  });

  it.each([false, true])("shows Default while the settings load with nothing remembered and system dark = %s", (dark) => {
    stubSystemScheme(dark);

    renderHook(() => useAppearance(undefined));

    expect(scheme()).toBe("default");
  });

  it("keeps the remembered appearance while the settings load", () => {
    stubSystemScheme(false);
    renderHook(() => useAppearance("dark")).unmount();
    delete document.documentElement.dataset.scheme;

    renderHook(() => useAppearance(undefined));

    expect(scheme()).toBe("dark");
  });

  it("switches between the default, light and dark schemes when the appearance changes", () => {
    stubSystemScheme(false);
    const { rerender } = renderHook(({ appearance }) => useAppearance(appearance), { initialProps: { appearance: "default" as Appearance } });
    expect(scheme()).toBe("default");

    rerender({ appearance: "dark" });
    expect(scheme()).toBe("dark");

    rerender({ appearance: "light" });
    expect(scheme()).toBe("light");
  });

  it("ignores a macOS change while the appearance is Default", () => {
    const system = stubSystemScheme(false);
    renderHook(() => useAppearance("default"));

    system.set(true);

    expect(scheme()).toBe("default");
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
