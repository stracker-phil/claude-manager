import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import type { Icon } from "../api";
import { ItemList } from "../list/ItemList";
import { listView, row, section } from "../test/listView";

const iconOf = (name: string) => screen.getByRole("option", { name }).querySelector("svg");

function renderRows(icons: Icon[]) {
  const rows = icons.map((icon) => row({ id: `row:${icon}`, icon, name: icon }));
  render(<ItemList view={listView({ sections: [section({ key: "all", title: "All", rows })] })} />);
}

describe("GlyphIcon in list rows", () => {
  it.each<Icon>(["claudeMd", "rule", "memoryNote", "skill", "command", "agent", "outputStyle", "mcpServer"])(
    "tints the %s item-type icon with its type color",
    (icon) => {
      renderRows([icon]);

      expect(iconOf(icon)).toHaveClass("type-icon");
    },
  );

  it.each<Icon>(["all", "hook", "settings", "user", "project", "plugin", "folder", "file"])("leaves the %s icon neutral", (icon) => {
    renderRows([icon]);

    expect(iconOf(icon)).toBeInTheDocument();
    expect(iconOf(icon)).not.toHaveClass("type-icon");
  });
});
