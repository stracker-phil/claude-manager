import { applyAppearance, resolveScheme, useAppearance as useBurrowAppearance, type SchemeChoice } from "@burrow/ui";
import type { Appearance } from "../api";

/** The appearance setting (`settings.appearance`): Default, or Automatic following macOS, or Light or Dark. */
export type { Appearance } from "../api";

/** Default (ADR 0039) is a scheme of its own, the same in both macOS modes: dark chrome around light content. */
function schemeChoice(appearance: Appearance): SchemeChoice {
  return appearance === "default" ? { light: "default", dark: "default" } : appearance;
}

/** The palette name (`data-scheme`) an appearance shows in the given macOS mode. */
export function schemeFor(appearance: Appearance, darkSystem: boolean): string {
  return resolveScheme(schemeChoice(appearance), darkSystem);
}

/** Paints the Default appearance (the setting of a new install) before the first render, so the first paint has
 *  colors. */
export function applyInitialLook() {
  applyAppearance(schemeChoice("default"));
}

/** Keeps the window's scheme in step with `appearance`, and on Automatic with macOS. */
export function useAppearance(appearance: Appearance = "default") {
  useBurrowAppearance(schemeChoice(appearance));
}
