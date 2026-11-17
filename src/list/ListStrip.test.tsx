import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { ListStrip } from "./ListStrip";
import { resetList, useList } from "./state";

const search = () => screen.getByRole("searchbox", { name: "Search" });

beforeEach(() => resetList());

describe("ListStrip", () => {
  it("shows what is typed in the search", async () => {
    render(<ListStrip />);

    await userEvent.type(search(), "style");

    expect(search()).toHaveValue("style");
    expect(useList.getState().search).toBe("style");
  });

  it("clears the search on Escape", async () => {
    resetList({ search: "style" });
    render(<ListStrip />);

    await userEvent.type(search(), "{Escape}");

    expect(search()).toHaveValue("");
  });

  it("takes the focus when the search is asked for", () => {
    render(<ListStrip />);

    act(() => useList.getState().focusSearch());

    expect(search()).toHaveFocus();
  });

  it.each(["Every Session Only", "Sort by Cost"])("switches %s on and off", async (label) => {
    render(<ListStrip />);
    expect(screen.getByRole("button", { name: label })).toHaveAttribute("aria-pressed", "false");

    await userEvent.click(screen.getByRole("button", { name: label }));
    expect(screen.getByRole("button", { name: label })).toHaveAttribute("aria-pressed", "true");

    await userEvent.click(screen.getByRole("button", { name: label }));
    expect(screen.getByRole("button", { name: label })).toHaveAttribute("aria-pressed", "false");
  });

  it("shows a restored toggle as on", () => {
    resetList({ sortByCost: true });

    render(<ListStrip />);

    expect(screen.getByRole("button", { name: "Sort by Cost" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "Every Session Only" })).toHaveAttribute("aria-pressed", "false");
  });
});
