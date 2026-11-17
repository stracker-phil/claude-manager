import { describe, expect, it } from "vitest";
import type { MenuShortcut } from "../api";
import { shortcutLabel, withKey } from "./withKey";

const shortcuts: MenuShortcut[] = [
  { menu: "Go", label: "Back", command: "page:history.back", defaultKey: "Mod+[", key: "Mod+[" },
  { menu: "Go", label: "Forward", command: "page:history.forward", defaultKey: "Mod+]", key: null },
];

describe("shortcutLabel", () => {
  it("shows the command's key as the menus do", () => {
    expect(shortcutLabel(shortcuts, "page:history.back")).toBe("⌘[");
  });

  it.each([
    ["an unknown command", shortcuts, "page:nope"],
    ["a command whose key was removed", shortcuts, "page:history.forward"],
    ["shortcuts not yet read", undefined, "page:history.back"],
  ])("has none for %s", (_name, list, command) => {
    expect(shortcutLabel(list, command)).toBeUndefined();
  });
});

describe("withKey", () => {
  it("ends the label with the key in parentheses", () => {
    expect(withKey(shortcuts, "Back", "page:history.back")).toBe("Back (⌘[)");
  });

  it("leaves the label alone without a key", () => {
    expect(withKey(undefined, "Back", "page:history.back")).toBe("Back");
  });
});
