import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList, useList } from "../list/state";
import { resetStore, useStore } from "../state/store";
import { SKILL_ID, row } from "../test/listView";
import { RemovalHost } from "./RemovalHost";
import { openRemoval, removable, useRemoval } from "./removal";

const mocked = vi.mocked(api, true);
const toasts = () => useStore.getState().toasts.map((t) => [t.kind, t.message]);
const removeButton = () => screen.getByRole("button", { name: "Remove" });
const skill = (removable = true) => row({ id: SKILL_ID, path: "/Users/demo/.claude/skills/release-notes/SKILL.md", icon: "skill", operations: ["duplicate"], removable });

async function openReview() {
  render(<RemovalHost />);
  await act(() => openRemoval(SKILL_ID));
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  resetList({ selected: SKILL_ID, selectedRow: skill() });
  useRemoval.setState({ review: null, busy: false });
});

describe("removable", () => {
  it.each([
    [true, true],
    [false, false],
  ])("is %s for a row Rust marks removable: %s", (flag, expected) => {
    expect(removable(skill(flag))).toBe(expected);
  });

  it("is false without a row", () => {
    resetList();

    expect(removable()).toBe(false);
  });
});

describe("Remove…", () => {
  it("shows nothing while no removal is open", () => {
    render(<RemovalHost />);

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("asks Rust for the plan of the row and reviews it with Cancel and Remove", async () => {
    await openReview();

    expect(mocked.planRemoval).toHaveBeenCalledWith(SKILL_ID);
    expect(screen.getByRole("dialog", { name: "Save Release Notes" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    expect(removeButton()).toBeEnabled();
    expect(screen.queryByRole("button", { name: "Apply" })).not.toBeInTheDocument();
  });

  it("applies the plan on Remove, clears the selection, reports Rust's message and closes", async () => {
    await openReview();

    await userEvent.click(removeButton());

    expect(mocked.applyRemoval).toHaveBeenCalledWith("plan-1");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(toasts()).toEqual([["success", "Move Skill Release notes to the Trash"]]);
    expect(useList.getState().selected).toBeNull();
  });

  it("removes on ⌘↩", async () => {
    await openReview();

    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

    expect(mocked.applyRemoval).toHaveBeenCalledWith("plan-1");
  });

  it("shows Rust's reason, keeps the selection and closes when the removal fails", async () => {
    mocked.applyRemoval.mockRejectedValue({ kind: "conflict", message: "The file changed since it was opened", field: null });
    await openReview();

    await userEvent.click(removeButton());

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(toasts()).toEqual([["error", "The file changed since it was opened"]]);
    expect(useList.getState().selected).toBe(SKILL_ID);
  });

  it.each([
    ["on its button", () => userEvent.click(screen.getByRole("button", { name: "Cancel" }))],
    ["on Escape", () => userEvent.keyboard("{Escape}")],
  ])("drops the plan and removes nothing when cancelled %s", async (_, cancel) => {
    await openReview();

    await cancel();

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(mocked.discardPlan).toHaveBeenCalledWith("plan-1");
    expect(mocked.applyRemoval).not.toHaveBeenCalled();
    expect(useList.getState().selected).toBe(SKILL_ID);
  });

  it("tells why when Rust refuses the plan and opens no review", async () => {
    mocked.planRemoval.mockRejectedValue({ kind: "invalid", message: "It lives in a managed folder", field: null });

    await openReview();

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(toasts()).toEqual([["error", "Can't remove this: It lives in a managed folder"]]);
  });
});
