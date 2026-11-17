import { describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { DEMO_PROJECT } from "../test/environment";
import { goToItem } from "../test/goTo";
import type { PaletteCommand } from "./commands";
import { itemCommands, projectCommands } from "./goTo";
import { MIXED_ITEM_LIMIT, paletteSections } from "./sections";

const command = (label: string, patch: Partial<PaletteCommand> = {}): PaletteCommand => ({ id: label, label, section: "File", run: vi.fn(), ...patch });

const OTHER_PROJECT = { path: "/Users/demo/work/orchard-api", name: "orchard-api", displayPath: "~/work/orchard-api" };

const rows = {
  commands: [command("Reload Environment"), command("Open Project", { section: "File" })],
  items: itemCommands([
    goToItem({ id: "skill:release-notes", name: "Release Notes", recent: true }),
    goToItem({ id: "rule:style", name: "style", slug: "", detail: "Rule · User" }),
    goToItem({ id: "agent:reviewer", name: "reviewer", slug: "", detail: "Agent · Local" }),
  ]),
  ...projectCommands([DEMO_PROJECT, OTHER_PROJECT], DEMO_PROJECT.path, "Mod+Shift+O"),
};

const headings = (sections: ReturnType<typeof paletteSections>) => sections.map((s) => s.heading);
const labels = (sections: ReturnType<typeof paletteSections>) => sections.flatMap((s) => s.commands.map((c) => c.label));

describe("paletteSections", () => {
  describe("with the @ prefix", () => {
    it("lists the recently opened items, then the rest, while nothing is typed", () => {
      const sections = paletteSections("items", "", rows);

      expect(headings(sections)).toEqual(["Recently Opened", "Items"]);
      expect(labels(sections)).toEqual(["Release Notes", "style", "reviewer"]);
    });

    it("lists the matches in one Items section, ties in Rust's order", () => {
      const sections = paletteSections("items", "re", rows);

      expect(headings(sections)).toEqual(["Items"]);
      expect(labels(sections)).toEqual(["Release Notes", "reviewer"]);
    });

    it("lists nothing when no item matches", () => {
      expect(paletteSections("items", "zzzz", rows)).toEqual([]);
    });
  });

  describe("with the : prefix", () => {
    it("lists the recent projects, then No Project and Open Project with its key", () => {
      const sections = paletteSections("projects", "", rows);

      expect(headings(sections)).toEqual(["Recent Projects", "Project"]);
      expect(labels(sections)).toEqual(["northwind-notes", "orchard-api", "No Project", "Open Project"]);
      expect(sections[1].commands[1].binding).toBe("Mod+Shift+O");
    });

    it("checks the open project", () => {
      const checked = paletteSections("projects", "", rows).flatMap((s) => s.commands).filter((c) => c.checked);

      expect(checked.map((c) => c.label)).toEqual(["northwind-notes"]);
    });

    it("checks No Project when none is open", () => {
      const none = { ...rows, ...projectCommands([DEMO_PROJECT], null) };

      const checked = paletteSections("projects", "", none).flatMap((s) => s.commands).filter((c) => c.checked);

      expect(checked.map((c) => c.label)).toEqual(["No Project"]);
    });
  });

  describe("without a prefix", () => {
    it("lists the commands under their menus while nothing is typed, and no items or projects", () => {
      const sections = paletteSections(null, "", rows);

      expect(headings(sections)).toEqual(["File"]);
      expect(labels(sections)).toEqual(["Reload Environment", "Open Project"]);
    });

    it("adds the matching items and recent projects below the commands", () => {
      const sections = paletteSections(null, "re", rows);

      expect(headings(sections)).toEqual(["Commands", "Items", "Projects"]);
      expect(labels(sections)).toEqual(["Reload Environment", "Open Project", "Release Notes", "reviewer", "northwind-notes", "orchard-api"]);
    });

    it("leaves out No Project and Open Project, which are menu commands already", () => {
      const sections = paletteSections(null, "project", rows);

      expect(labels(sections)).toEqual(["Open Project", "northwind-notes", "orchard-api"]);
    });

    it("shows at most MIXED_ITEM_LIMIT items", () => {
      const many = itemCommands(Array.from({ length: MIXED_ITEM_LIMIT + 4 }, (_, i) => goToItem({ id: `skill:s${i}`, name: `Skill ${i}`, slug: "", detail: "Skill · User" })));

      const items = paletteSections(null, "skill", { ...rows, items: many }).find((s) => s.heading === "Items");

      expect(items?.commands).toHaveLength(MIXED_ITEM_LIMIT);
    });
  });

  describe("with the > prefix", () => {
    it("lists the menu commands only", () => {
      const withSettings = { ...rows, commands: [...rows.commands, command("Settings: Look", { section: "Settings", settings: true })] };

      expect(labels(paletteSections("commands", "", withSettings))).toEqual(["Reload Environment", "Open Project"]);
    });
  });
});
