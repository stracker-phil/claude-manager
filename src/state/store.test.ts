import { beforeEach, describe, expect, it } from "vitest";
import { openPalette, resetStore, useStore } from "./store";

const state = () => useStore.getState();

beforeEach(() => {
  resetStore();
});

describe("command palette", () => {
  it("is closed at first, opens and closes", () => {
    expect(state().paletteOpen).toBe(false);

    state().setPaletteOpen(true);
    expect(state().paletteOpen).toBe(true);

    state().setPaletteOpen(false);
    expect(state().paletteOpen).toBe(false);
  });

  it("openPalette opens it with the prefix typed", () => {
    openPalette(":");

    expect(state()).toMatchObject({ paletteOpen: true, paletteText: ":" });
  });

  it("opens with the text it is given and with none when it is opened plainly afterwards", () => {
    state().setPaletteOpen(true, "@");
    expect(state().paletteText).toBe("@");

    state().setPaletteOpen(true);
    expect(state().paletteText).toBe("");
  });
});

describe("layout", () => {
  it("shows the sidebar at first and toggles it", () => {
    expect(state().sidebarHidden).toBe(false);

    state().toggleSidebar();
    expect(state().sidebarHidden).toBe(true);

    state().toggleSidebar();
    expect(state().sidebarHidden).toBe(false);
  });
});
