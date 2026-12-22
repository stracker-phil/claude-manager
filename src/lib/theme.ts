import { applyRememberedAppearance, rememberedAppearance, useAppearance as useBurrowAppearance, type SchemeChoice } from "@burrow/ui";
import type { Appearance } from "../api";

/** The appearance setting (`settings.appearance`): Default, or Automatic following macOS, or Light or Dark. */
export type { Appearance } from "../api";

/** Default (ADR 0040) is a scheme of its own, the same in both macOS modes: dark chrome around light content. */
function schemeChoice(appearance: Appearance): SchemeChoice {
  return appearance === "default" ? { light: "default", dark: "default" } : appearance;
}

const FIRST_RUN_LOOK = schemeChoice("default");

/** Paints the appearance the last window had, or Default (a new install's), before the first render. */
export function applyInitialLook() {
  applyRememberedAppearance(FIRST_RUN_LOOK);
}

/** Keeps the window's scheme in step with `appearance`, and on Automatic with macOS. While the settings load
 *  (undefined) it stays as `applyInitialLook` painted it. */
export function useAppearance(appearance: Appearance | undefined) {
  const paintedLook = rememberedAppearance()?.scheme ?? FIRST_RUN_LOOK;
  useBurrowAppearance(appearance ? schemeChoice(appearance) : paintedLook);
}
