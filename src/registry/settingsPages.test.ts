import { act, renderHook } from "@testing-library/react";
import { beforeAll, describe, expect, it } from "vitest";
import { registerSettingsPage, settingsPages, useSettingsPages, type SettingsPage } from "./settingsPages";

const page = (patch: Partial<SettingsPage> & Pick<SettingsPage, "id" | "title">): SettingsPage => ({
  group: "App",
  order: 0,
  component: () => null,
  ...patch,
});

const mine = (ids: string[]) => ids.filter((id) => id.startsWith("t-"));
const mineInOrder = () => mine(settingsPages().map((p) => p.id));

beforeAll(() => {
  registerSettingsPage(page({ id: "t-beta", title: "Beta", order: -90 }));
  registerSettingsPage(page({ id: "t-alpha", title: "Alpha", order: -90 }));
  registerSettingsPage(page({ id: "t-first", title: "Zed", order: -100 }));
});

describe("settingsPages", () => {
  it("lists pages by order, then by title", () => {
    expect(mineInOrder()).toEqual(["t-first", "t-alpha", "t-beta"]);
  });

  it("replaces the page registered under the same id", () => {
    registerSettingsPage(page({ id: "t-replaced", title: "Old Title", order: -70 }));
    registerSettingsPage(page({ id: "t-replaced", title: "New Title", order: -70 }));

    const matches = settingsPages().filter((p) => p.id === "t-replaced");
    expect(matches.map((p) => p.title)).toEqual(["New Title"]);
  });

  describe("groups", () => {
    beforeAll(() => {
      registerSettingsPage(page({ id: "t-system", title: "Disks", group: "System", order: -300 }));
      registerSettingsPage(page({ id: "t-zebra", title: "Stripes", group: "Zebra Crossing", order: -300 }));
      registerSettingsPage(page({ id: "t-aardvark", title: "Ants", group: "Aardvark Den", order: 500 }));
    });

    it("lists App, then System, then other groups by name, whatever the order values", () => {
      const groups = settingsPages().map((p) => p.group);

      expect(groups.indexOf("System")).toBeGreaterThan(groups.lastIndexOf("App"));
      expect(groups.indexOf("Aardvark Den")).toBeGreaterThan(groups.lastIndexOf("System"));
      expect(groups.indexOf("Zebra Crossing")).toBeGreaterThan(groups.lastIndexOf("Aardvark Den"));
    });
  });
});

describe("useSettingsPages", () => {
  it("lists the registered pages", () => {
    const { result } = renderHook(() => useSettingsPages());

    expect(result.current.map((p) => p.id)).toContain("t-beta");
  });

  it("lists a page that is registered after it rendered", () => {
    const { result } = renderHook(() => useSettingsPages());

    act(() => registerSettingsPage(page({ id: "t-late", title: "Late", order: -60 })));

    expect(result.current.map((p) => p.id)).toContain("t-late");
  });
});
