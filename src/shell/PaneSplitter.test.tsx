import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { PaneSplitter } from "./PaneSplitter";

const LIMITS = { min: 300, max: 640, default: 420 };

const onResize = vi.fn();
const onCommit = vi.fn();

function renderSplitter(room: () => number = () => Infinity) {
  render(<PaneSplitter label="List Width" className="pane-splitter--list" width={420} limits={LIMITS} room={room} onResize={onResize} onCommit={onCommit} />);
  return screen.getByRole("separator", { name: "List Width" });
}

const dragBy = (handle: HTMLElement, dx: number) =>
  userEvent.pointer([
    { keys: "[MouseLeft>]", target: handle, coords: { clientX: 500 } },
    { coords: { clientX: 500 + dx } },
    { keys: "[/MouseLeft]" },
  ]);

beforeAll(() => {
  HTMLElement.prototype.setPointerCapture = () => {};
});

beforeEach(() => vi.clearAllMocks());

describe("PaneSplitter", () => {
  it("shows its width and limits as a vertical separator", () => {
    const handle = renderSplitter();

    expect(handle).toHaveAttribute("aria-orientation", "vertical");
    expect(handle).toHaveAttribute("aria-valuenow", "420");
    expect(handle).toHaveAttribute("aria-valuemin", "300");
    expect(handle).toHaveAttribute("aria-valuemax", "640");
  });

  it("follows the pointer while dragging and commits the width when it is released", async () => {
    const handle = renderSplitter();

    await dragBy(handle, 50);

    expect(onResize).toHaveBeenLastCalledWith(470);
    expect(onCommit).toHaveBeenCalledWith(470);
  });

  it.each([
    ["the maximum", 500, 640],
    ["the minimum", -500, 300],
  ])("keeps the width within %s", async (_name, dx, expected) => {
    const handle = renderSplitter();

    await dragBy(handle, dx);

    expect(onResize).toHaveBeenLastCalledWith(expected);
    expect(onCommit).toHaveBeenCalledWith(expected);
  });

  it("keeps the width within what the window leaves", async () => {
    const handle = renderSplitter(() => 500);

    await dragBy(handle, 200);

    expect(onCommit).toHaveBeenCalledWith(500);
  });

  it("commits nothing when it is released where it started", async () => {
    const handle = renderSplitter();

    await dragBy(handle, 0);

    expect(onCommit).not.toHaveBeenCalled();
  });

  it("marks the window as resizing only while dragging", async () => {
    const handle = renderSplitter();
    const user = userEvent.setup();

    await user.pointer([{ keys: "[MouseLeft>]", target: handle, coords: { clientX: 500 } }]);
    expect(document.documentElement).toHaveClass("is-resizing");

    await user.pointer({ keys: "[/MouseLeft]", target: handle });
    expect(document.documentElement).not.toHaveClass("is-resizing");
  });

  it("commits the default width on a double-click", async () => {
    const handle = renderSplitter();

    await userEvent.dblClick(handle);

    expect(onCommit).toHaveBeenLastCalledWith(420);
  });
});
