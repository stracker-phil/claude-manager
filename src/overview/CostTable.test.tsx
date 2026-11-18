import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { resetList, useList } from "../list/state";
import { costRow } from "../test/overview";
import { CostTable } from "./CostTable";

const CORE = costRow({ label: "Claude Code core", icon: null, key: null, items: "—", everySession: "16k", whenUsed: "—" });

beforeEach(() => resetList());

describe("CostTable", () => {
  it("shows a row's name, items, every-session and when-used cost under their column headers", () => {
    render(<CostTable title="By source" rows={[costRow()]} />);

    const table = within(screen.getByRole("region", { name: "By source" }));
    expect(table.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(["Name", "Items", "Every session", "When used"]);
    expect(table.getByRole("row", { name: /^User\s*4\s*1\.2k\s*300$/ })).toBeInTheDocument();
  });

  it("shows the core as plain text with no button", () => {
    render(<CostTable title="By source" rows={[CORE, costRow()]} />);

    expect(screen.getByRole("rowheader", { name: "Claude Code core" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Claude Code core" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "User" })).toBeInTheDocument();
  });

  it("selects the row's group in its mode, with no item selected, when the name is clicked", async () => {
    resetList({ mode: "files", selected: "skill:a" });
    render(<CostTable title="By type" rows={[costRow({ label: "Skills", icon: "skill", mode: "types", key: "skill" })]} />);

    await userEvent.click(screen.getByRole("button", { name: "Skills" }));

    expect(useList.getState()).toMatchObject({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: null, selectedRow: null });
  });

  it("selects the same group again on a second click", async () => {
    render(<CostTable title="By source" rows={[costRow()]} />);

    await userEvent.click(screen.getByRole("button", { name: "User" }));
    await userEvent.click(screen.getByRole("button", { name: "User" }));

    expect(useList.getState()).toMatchObject({ mode: "sources", sidebar: { kind: "group", key: "user" } });
  });

  it("marks a row that is dimmed, such as a plugin that is off", () => {
    render(<CostTable title="By source" rows={[costRow(), costRow({ label: "acme-tools", key: "plugin:acme-tools", dimmed: true })]} />);

    expect(screen.getByRole("row", { name: /acme-tools/ })).toHaveClass("cost-table__row--dimmed");
    expect(screen.getByRole("row", { name: /^User/ })).not.toHaveClass("cost-table__row--dimmed");
  });
});
