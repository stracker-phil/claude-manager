import { useEffect, useState } from "react";
import type { Appearance } from "../api";

/** The appearance setting (`settings.appearance`): Default, or Automatic following macOS, or Light or Dark. */
export type { Appearance } from "../api";

/** A palette's scheme (`palettes/<scheme>.css`). */
export type Scheme = "light" | "dark";

/** The content's scheme (`data-scheme`) and the main window chrome's (`data-chrome`, ADR 0039). */
export type Look = { scheme: Scheme; chrome: Scheme };

const DARK_QUERY = "(prefers-color-scheme: dark)";

const systemDark = () => window.matchMedia?.(DARK_QUERY).matches ?? false;

export function lookFor(appearance: Appearance, darkSystem: boolean): Look {
  if (appearance === "default") return { scheme: "light", chrome: "dark" };
  const scheme = appearance === "system" ? (darkSystem ? "dark" : "light") : appearance;
  return { scheme, chrome: scheme };
}

/** Changes the look on <html> at once. WebKit leaves a color with a transition stale when only an inherited
 *  custom property changes, so transitions pause while the window restyles. */
function applyLook({ scheme, chrome }: Look) {
  const root = document.documentElement;
  if (root.dataset.scheme === scheme && root.dataset.chrome === chrome) return;
  root.classList.add("restyling");
  root.dataset.scheme = scheme;
  root.dataset.chrome = chrome;
  // Restyles now, while nothing transitions.
  void root.offsetHeight;
  requestAnimationFrame(() => root.classList.remove("restyling"));
}

/** Paints the look of the Default appearance (the setting of a new install) before the first render, so the
 *  first paint has colors. */
export function applyInitialLook() {
  applyLook(lookFor("default", systemDark()));
}

/** Keeps the window's look in step with `appearance`, and on Automatic with macOS. */
export function useAppearance(appearance: Appearance = "default") {
  const [dark, setDark] = useState(systemDark);
  useEffect(() => {
    const media = window.matchMedia?.(DARK_QUERY);
    if (!media) return;
    const follow = () => setDark(media.matches);
    media.addEventListener("change", follow);
    return () => media.removeEventListener("change", follow);
  }, []);
  useEffect(() => applyLook(lookFor(appearance, dark)), [appearance, dark]);
}
