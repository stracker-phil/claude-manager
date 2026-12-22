import { MenuHost } from "@burrow/ui";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetEditor } from "../editing/state";
import { resetList } from "../list/state";
import { resetStore } from "../state/store";
import { planView } from "../test/editing";
import { FOLDER_ID, SKILL_ID } from "../test/listView";
import { PROJECT_PLACE, USER_PLACE, newFileForm, newItemForm, operationCheck, transferForm } from "../test/operations";
import { openNewFile, openNewItem, openTransfer } from "./actions";
import { OperationsHost } from "./OperationsHost";
import { resetOperations, useOperations } from "./state";

const mocked = vi.mocked(api, true);
const nameError = { field: "name", message: "Give it a name" };
const create = () => screen.getByRole("button", { name: "Create" });
const field = (name: string) => screen.getByRole("textbox", { name });
const location = () => screen.getByRole("button", { name: "Location" });
/** Opens the Location pop-up and returns its menu. */
const openLocations = async () => {
  await userEvent.click(location());
  return within(screen.getByRole("menu", { name: "Location" }));
};
const renderHost = () =>
  render(
    <>
      <OperationsHost />
      <MenuHost />
    </>,
  );

beforeEach(async () => {
  Object.assign(api, (await import("../test/apiMock")).createApiMock());
  resetStore();
  resetList();
  resetEditor();
  resetOperations();
});

afterEach(() => vi.useRealTimers());

describe("OperationsHost", () => {
  it("shows nothing while no sheet is open", () => {
    renderHost();

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  describe("New Item", () => {
    const open = async (form = newItemForm()) => {
      mocked.newItemForm.mockResolvedValue(form);
      renderHost();
      await act(() => openNewItem());
    };

    it("lists the types and places and keeps Create off until the check is clean", async () => {
      mocked.checkNewItem.mockResolvedValue(operationCheck({ errors: [nameError] }));
      await open();

      expect(screen.getByRole("dialog", { name: "New Item" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Type" })).toHaveTextContent("Skill");
      const places = await openLocations();
      expect(places.getAllByRole("menuitemradio").map((o) => o.textContent)).toEqual([
        "User · Default",
        "Project · northwind-notes",
        "Project (Only You) · northwind-notes",
      ]);
      await userEvent.keyboard("{Escape}");
      await userEvent.click(screen.getByRole("button", { name: "Type" }));
      const menu = within(screen.getByRole("menu", { name: "Type" }));
      expect(menu.getAllByRole("menuitemradio").map((o) => [o.textContent, o.getAttribute("aria-checked")])).toEqual([
        ["Skill", "true"],
        ["Agent", "false"],
        ["Rule", "false"],
        ["Output Style", "false"],
        ["CLAUDE.md", "false"],
      ]);
      await waitFor(() => expect(mocked.checkNewItem).toHaveBeenCalled());
      await act(async () => {});
      expect(create()).toBeDisabled();
    });

    it("shows each place's folder as the tooltip of its row", async () => {
      await open();

      const places = await openLocations();

      expect(places.getAllByRole("menuitemradio").map((o) => [o.textContent, o.getAttribute("title")])).toEqual([
        ["User · Default", "~/.claude"],
        ["Project · northwind-notes", "~/work/northwind-notes"],
        ["Project (Only You) · northwind-notes", "~/work/northwind-notes"],
      ]);
    });

    it("hides the name error until the name was touched, then shows it", async () => {
      await open();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      mocked.checkNewItem.mockResolvedValue(operationCheck({ errors: [nameError] }));

      await userEvent.type(field("Name"), "a");
      await userEvent.clear(field("Name"));

      expect(await screen.findByRole("alert")).toHaveTextContent("Give it a name");
      expect(field("Name")).toBeInvalid();
      expect(field("Name")).toHaveAccessibleDescription("Give it a name");
      expect(field("Description")).toBeValid();
      expect(field("Description")).not.toHaveAccessibleDescription();
    });

    it.each(["Type", "Location", "Name", "Description"])("names the %s field by its visible label", async (label) => {
      await open();

      const caption = screen.getByText(label, { selector: "label" });

      expect(screen.getByLabelText(label)).toHaveAttribute("id", caption.getAttribute("for"));
    });

    it.each([
      ["Description", "description", newItemForm()],
      ["Applies to", "paths", newItemForm({ type: "rule" })],
    ])("ties Rust's error to the %s field once it was filled in", async (label, errorField, form) => {
      await open(form);
      mocked.checkNewItem.mockResolvedValue(operationCheck({ errors: [{ field: errorField, message: "Not usable" }] }));

      await userEvent.type(field(label), "docs{Enter}");

      expect(await screen.findByRole("alert")).toHaveTextContent("Not usable");
      expect(field(label)).toBeInvalid();
      expect(field(label)).toHaveAccessibleDescription("Not usable");
    });

    it("shows a place error at once", async () => {
      await open(newItemForm({ check: operationCheck({ errors: [{ field: "place", message: "Plugin folders are read-only" }] }) }));

      expect(screen.getByRole("alert")).toHaveTextContent("Plugin folders are read-only");
      expect(location()).toHaveAttribute("aria-invalid", "true");
    });

    it("shows the target and the warning Rust reports and enables Create", async () => {
      await open(newItemForm({ check: operationCheck({ target: "~/.claude/skills/release-summary/SKILL.md", warning: "A skill named release-summary exists in Project" }) }));

      expect(screen.getByText("~/.claude/skills/release-summary/SKILL.md")).toBeInTheDocument();
      expect(screen.getByText("Creates")).toBeInTheDocument();
      expect(screen.getByRole("status")).toHaveTextContent("A skill named release-summary exists in Project");
      expect(create()).toBeEnabled();
    });

    it("sends what was typed to Rust's check and reviews the plan on Create", async () => {
      await open(newItemForm({ check: operationCheck({ target: "~/.claude/skills/release-summary/SKILL.md" }) }));
      mocked.planNewItem.mockResolvedValue(planView({ id: "plan-7", summary: "Create release-summary" }));

      await userEvent.type(field("Name"), "release-summary");
      await userEvent.type(field("Description"), "Summarizes releases");
      await userEvent.click(create());

      expect(mocked.planNewItem).toHaveBeenCalledWith({ type: "skill", place: USER_PLACE, name: "release-summary", description: "Summarizes releases", paths: [] });
      expect(await screen.findByRole("dialog", { name: "Create release-summary" })).toBeInTheDocument();
    });

    it("turns Name and Description off for CLAUDE.md and enables the places only it takes", async () => {
      await open();

      await userEvent.click(screen.getByRole("button", { name: "Type" }));
      await userEvent.click(screen.getByRole("menuitemradio", { name: "CLAUDE.md" }));

      expect(field("Name")).toBeDisabled();
      expect(field("Description")).toBeDisabled();
      const places = await openLocations();
      expect(places.getByRole("menuitemradio", { name: "Project (Only You) · northwind-notes" })).not.toHaveAttribute("aria-disabled");
    });

    it("keeps the CLAUDE.md-only place off for other types", async () => {
      await open();

      const places = await openLocations();
      expect(places.getByRole("menuitemradio", { name: "Project (Only You) · northwind-notes" })).toHaveAttribute("aria-disabled", "true");
      expect(places.getByRole("menuitemradio", { name: "Project · northwind-notes" })).not.toHaveAttribute("aria-disabled");
    });

    it("asks for the globs a rule applies to instead of a description", async () => {
      await open(newItemForm({ type: "rule" }));

      expect(screen.getByRole("textbox", { name: "Applies to" })).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Description" })).not.toBeInTheDocument();
    });

    it("chooses another place", async () => {
      await open();

      const places = await openLocations();
      await userEvent.click(places.getByRole("menuitemradio", { name: "Project · northwind-notes" }));

      expect(useOperations.getState().sheet?.request).toMatchObject({ place: PROJECT_PLACE });
    });

    it("closes on Cancel and on Escape", async () => {
      await open();
      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

      await act(() => openNewItem());
      await userEvent.keyboard("{Escape}");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });

  describe("New File", () => {
    const open = async (form = newFileForm()) => {
      mocked.newFileForm.mockResolvedValue(form);
      renderHost();
      await act(() => openNewFile(FOLDER_ID));
    };

    it("shows the folder and the name field", async () => {
      await open();

      expect(screen.getByRole("dialog", { name: "New File" })).toBeInTheDocument();
      expect(screen.getByText("~/.claude/skills")).toBeInTheDocument();
      expect(create()).toBeDisabled();
    });

    it("shows a place error under the name at once", async () => {
      await open(newFileForm({ check: operationCheck({ errors: [{ field: "place", message: "Not an owned folder" }] }) }));

      expect(screen.getByRole("alert")).toHaveTextContent("Not an owned folder");
      expect(field("Name")).toBeInvalid();
      expect(field("Name")).toHaveAccessibleDescription("Not an owned folder");
    });

    it("captions the folder and the name field with visible labels", async () => {
      await open();

      expect(screen.getByText("In", { selector: "label" })).toBeInTheDocument();
      expect(screen.getByLabelText("Name")).toBe(field("Name"));
      expect(screen.getByText("Name", { selector: "label" })).toBeInTheDocument();
    });

    it("opens the review on Return while the check allows it", async () => {
      await open(newFileForm({ check: operationCheck({ target: "~/.claude/skills/notes.md" }) }));

      await userEvent.type(field("Name"), "notes.md{Enter}");

      expect(await screen.findByRole("button", { name: "Apply" })).toBeInTheDocument();
      expect(mocked.planNewFile).toHaveBeenCalledWith({ row: FOLDER_ID, name: "notes.md" });
    });

    it("stays on the sheet on Return while the check blocks it", async () => {
      mocked.checkNewFile.mockResolvedValue(operationCheck({ errors: [nameError] }));
      await open();

      await userEvent.type(field("Name"), "notes.md{Enter}");

      expect(screen.getByRole("dialog", { name: "New File" })).toBeInTheDocument();
      expect(mocked.planNewFile).not.toHaveBeenCalled();
    });

    it("sends the name to Rust when Create is chosen", async () => {
      await open(newFileForm({ check: operationCheck({ target: "~/.claude/skills/notes.md" }) }));

      await userEvent.type(field("Name"), "notes.md");
      await userEvent.click(create());

      expect(mocked.planNewFile).toHaveBeenCalledWith({ row: FOLDER_ID, name: "notes.md" });
    });
  });

  describe("transfer sheets", () => {
    const open = async (operation: Parameters<typeof openTransfer>[0], patch = {}) => {
      mocked.transferForm.mockResolvedValue(transferForm({ operation, ...patch }));
      renderHost();
      await act(() => openTransfer(operation, SKILL_ID));
    };

    it("Duplicate asks for a place and a name and shows where the copy goes", async () => {
      await open("duplicate");

      expect(screen.getByRole("dialog", { name: "Duplicate Release Notes" })).toBeInTheDocument();
      expect(field("Name")).toHaveValue("release-notes-copy");
      expect(screen.getByText("Copies to")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Duplicate" })).toBeEnabled();
      const places = await openLocations();
      expect(places.getByRole("menuitemradio", { name: "User · Default" })).toHaveAttribute("aria-checked", "true");
    });

    it("Move keeps the name and offers only the place", async () => {
      await open("move");

      expect(location()).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Name" })).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Move" })).toBeInTheDocument();
    });

    it.each([
      ["rename", "Rename", "Renames to"],
      ["convert", "Convert", "Becomes"],
    ] as const)("%s offers only the name", async (operation, action, verb) => {
      await open(operation, { check: operationCheck({ target: "~/.claude/skills/x/SKILL.md" }) });

      expect(screen.queryByRole("button", { name: "Location" })).not.toBeInTheDocument();
      expect(field("Name")).toHaveValue("release-notes");
      expect(screen.getByText(verb)).toBeInTheDocument();
      expect(screen.getByRole("button", { name: action })).toBeEnabled();
    });

    it("shows the name error at once because the name comes filled in", async () => {
      await open("rename", { check: operationCheck({ errors: [{ field: "name", message: "That name is taken" }] }) });

      expect(screen.getByRole("alert")).toHaveTextContent("That name is taken");
      expect(field("Name")).toBeInvalid();
      expect(field("Name")).toHaveAccessibleDescription("That name is taken");
      expect(screen.getByRole("button", { name: "Rename" })).toBeDisabled();
    });

    it("names the Duplicate sheet's fields by their visible labels", async () => {
      await open("duplicate");

      expect(screen.getByText("Location", { selector: "label" })).toBeInTheDocument();
      expect(screen.getByLabelText("Location")).toBe(location());
      expect(screen.getByText("Name", { selector: "label" })).toBeInTheDocument();
      expect(screen.getByLabelText("Name")).toBe(field("Name"));
    });

    it("shows a place error under the name when the place is fixed", async () => {
      await open("rename", { check: operationCheck({ errors: [{ field: "place", message: "CLAUDE.md can't be renamed" }] }) });

      expect(screen.getByRole("alert")).toHaveTextContent("CLAUDE.md can't be renamed");
    });

    it("hides the name for a form that doesn't allow editing it", async () => {
      await open("duplicate", { nameEditable: false });

      expect(screen.queryByRole("textbox", { name: "Name" })).not.toBeInTheDocument();
    });
  });

  describe("the debounced check", () => {
    const openFilled = async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderHost();
      await act(() => openNewFile(FOLDER_ID));
    };

    it("asks Rust again 150 ms after typing, not before", async () => {
      await openFilled();
      mocked.checkNewFile.mockClear();
      mocked.checkNewFile.mockResolvedValue(operationCheck({ target: "~/.claude/skills/notes.md" }));

      await userEvent.type(field("Name"), "notes.md", { delay: null });
      expect(mocked.checkNewFile).not.toHaveBeenCalled();
      await act(() => vi.advanceTimersByTimeAsync(150));

      expect(mocked.checkNewFile).toHaveBeenLastCalledWith({ row: FOLDER_ID, name: "notes.md" });
      expect(await screen.findByText("~/.claude/skills/notes.md")).toBeInTheDocument();
      expect(create()).toBeEnabled();
    });

    it("drops a check that finishes after the request changed again", async () => {
      await openFilled();
      let finishFirst: (check: ReturnType<typeof operationCheck>) => void = () => {};
      mocked.checkNewFile.mockReturnValueOnce(new Promise((resolve) => (finishFirst = resolve)));
      mocked.checkNewFile.mockResolvedValue(operationCheck({ target: "~/.claude/skills/notes-2.md" }));

      await userEvent.type(field("Name"), "n", { delay: null });
      await act(() => vi.advanceTimersByTimeAsync(150));
      await userEvent.type(field("Name"), "2", { delay: null });
      await act(() => vi.advanceTimersByTimeAsync(150));
      await act(async () => finishFirst(operationCheck({ target: "~/.claude/skills/stale.md" })));

      expect(await screen.findByText("~/.claude/skills/notes-2.md")).toBeInTheDocument();
      expect(screen.queryByText("~/.claude/skills/stale.md")).not.toBeInTheDocument();
    });
  });

  describe("the review", () => {
    it("shows the plan with a Back button that returns to the sheet as it was filled in", async () => {
      mocked.newFileForm.mockResolvedValue(newFileForm({ check: operationCheck({ target: "~/.claude/skills/notes.md" }) }));
      renderHost();
      await act(() => openNewFile(FOLDER_ID));
      await userEvent.type(field("Name"), "notes.md");
      await userEvent.click(create());

      expect(await screen.findByRole("button", { name: "Back" })).toBeInTheDocument();
      await userEvent.click(screen.getByRole("button", { name: "Back" }));

      expect(field("Name")).toHaveValue("notes.md");
      expect(mocked.discardPlan).toHaveBeenCalledWith("plan-1");
    });

    it("applies the plan on Apply", async () => {
      mocked.newFileForm.mockResolvedValue(newFileForm({ check: operationCheck({ target: "~/.claude/skills/notes.md" }) }));
      renderHost();
      await act(() => openNewFile(FOLDER_ID));
      await userEvent.type(field("Name"), "notes.md");
      await userEvent.click(create());

      await userEvent.click(await screen.findByRole("button", { name: "Apply" }));

      expect(mocked.applyOperation).toHaveBeenCalledWith("plan-1");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });
});
