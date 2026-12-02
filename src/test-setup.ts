import "@testing-library/jest-dom/vitest";
import { afterEach, vi } from "vitest";
import { cleanup } from "@testing-library/react";
import {
  closeMenu, resetConfirm, resetFocusFallback, resetOverlays, resetPageCommands, resetPrompt, resetToasts,
} from "@burrow/ui";

afterEach(cleanup);

// @burrow/ui keeps the open menu, toasts, questions and overlays as its own window state.
afterEach(() => {
  closeMenu();
  resetToasts();
  resetConfirm();
  resetPrompt();
  resetOverlays();
  resetPageCommands();
  resetFocusFallback();
});

class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}
globalThis.ResizeObserver ??= ResizeObserverStub as unknown as typeof ResizeObserver;

Element.prototype.scrollIntoView ??= () => {};

window.matchMedia ??= ((query: string) => ({
  matches: false,
  media: query,
  onchange: null,
  addEventListener: () => {},
  removeEventListener: () => {},
  addListener: () => {},
  removeListener: () => {},
  dispatchEvent: () => false,
})) as typeof window.matchMedia;

Object.defineProperty(navigator, "clipboard", {
  configurable: true,
  value: { writeText: vi.fn().mockResolvedValue(undefined) },
});

// The app runs on macOS only: `Mod` is ⌘.
Object.defineProperty(navigator, "platform", { configurable: true, value: "MacIntel" });
