import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ItemDetail, type ListRow } from "../api";
import { ConfirmHost } from "../components/ConfirmSheet";
import { MenuHost } from "../components/menu";
import { useMenu } from "../components/menu/state";
import { resetEditor, useEditor } from "../editing/state";
import { resetHistory, useHistory } from "../history/state";
import { resetList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { typeAtEnd } from "../test/codeMirror";
import { editForm, skillDraft } from "../test/editing";
import { itemDetail, outlineEntry, outlinedBody, paragraph } from "../test/itemDetail";
import { FOLDER_ID, FOLDER_PATH, SKILL_ID, SKILL_PATH, filesView, listView, row } from "../test/listView";
import { DetailPane } from "./DetailPane";
import { DetailStrip } from "./DetailStrip";
import { resetDetail, useDetail } from "./state";

const mocked = vi.mocked(api, true);

const skill = () => listView().sections[0].rows.find((r) => r.id === SKILL_ID)!;
const outlineButton = () => screen.getByRole("button", { name: "Outline" });
const sourceButton = () => screen.getByRole("button", { name: "Show Source" });
const revealButton = () => screen.getByRole("button", { name: "Reveal in Finder" });
const titled = (title: string) => new RegExp(`${title}$`);

function renderStrip(detail: Partial<ItemDetail> = {}, selected: ListRow = skill()) {
  resetList({ selected: selected.id, selectedRow: selected });
  mocked.itemDetail.mockResolvedValue(itemDetail({ id: selected.id, ...detail }));
  const view = listView({ sections: [{ key: "user", title: null, note: null, count: 1, rows: [selected] }] });
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <DetailStrip view={view} />
      <DetailPane view={view} />
      <MenuHost />
      <ConfirmHost />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.revealInFinder.mockResolvedValue(undefined);
  mocked.itemDraft.mockImplementation(async (id: string) => editForm({ id }));
  resetStore();
  resetList();
  resetDetail();
  resetEditor();
  resetHistory();
  useMenu.setState({ menu: null });
});

const realScrollIntoView = Element.prototype.scrollIntoView;
afterEach(() => {
  Element.prototype.scrollIntoView = realScrollIntoView;
});

describe("DetailStrip", () => {
  it("shows no buttons while no row is shown", () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <DetailStrip view={listView()} />
      </QueryClientProvider>,
    );

    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  describe("Edit", () => {
    const editButton = () => screen.getByRole("button", { name: "Edit" });

    describe("in the strip alone", () => {
      const buttonNames = () => screen.getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent);

      function renderBareStrip() {
        resetList({ selected: SKILL_ID, selectedRow: skill() });
        mocked.itemDetail.mockResolvedValue(itemDetail());
        render(
          <QueryClientProvider client={createQueryClient()}>
            <DetailStrip view={listView()} />
          </QueryClientProvider>,
        );
      }

      it("is the text button in the last slot, after the icon buttons", () => {
        renderBareStrip();

        expect(buttonNames()).toEqual(["Outline", "Show Source", "Show History", "Reveal in Finder", "Edit"]);
      });

      it("is replaced by Cancel and Save in the last slots while editing", async () => {
        renderBareStrip();
        await waitFor(() => expect(editButton()).toBeEnabled());

        await userEvent.click(editButton());

        await waitFor(() => expect(buttonNames()).toEqual(["Outline", "Show Source", "Show History", "Reveal in Finder", "Cancel", "Save"]));
      });
    });

    it("is disabled until the item's detail has arrived", () => {
      renderStrip();

      expect(editButton()).toBeDisabled();
    });

    it("opens the editor on the shown item, with Cancel and Save in its place", async () => {
      renderStrip();
      await waitFor(() => expect(editButton()).toBeEnabled());

      await userEvent.click(editButton());

      expect(await screen.findByRole("article", { name: "Editing Release Notes" })).toBeInTheDocument();
      expect(mocked.itemDraft).toHaveBeenCalledWith(SKILL_ID);
      expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
      expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
    });

    it("is disabled with its reason as the tooltip when Rust says the row can't be edited", async () => {
      renderStrip({ editBlocked: "Comes with the review-kit plugin; read-only" });
      await screen.findByRole("heading", { name: "Release Notes" });

      expect(editButton()).toBeDisabled();
      expect(screen.getByTitle("Edit: Comes with the review-kit plugin; read-only")).toBeInTheDocument();
    });

    it("is disabled for a folder, which has no text", async () => {
      const folder = filesView().sections[0].rows.find((r) => r.id === FOLDER_ID)!;
      renderStrip({ path: FOLDER_PATH, editBlocked: "A folder has no text to edit" }, folder);
      await screen.findByRole("heading");

      expect(editButton()).toBeDisabled();
      expect(screen.getByTitle("Edit: A folder has no text to edit")).toBeInTheDocument();
    });

    it("shows Rust's reason in a toast when the row can't be opened for editing", async () => {
      mocked.itemDraft.mockRejectedValue({ kind: "read_only", message: "Synced items are read-only", field: null });
      renderStrip();
      await waitFor(() => expect(editButton()).toBeEnabled());

      await userEvent.click(editButton());

      await waitFor(() => expect(useStore.getState().toasts.map((t) => [t.kind, t.message])).toEqual([["error", "Can't edit this: Synced items are read-only"]]));
      expect(screen.getByRole("button", { name: "Edit" })).toBeInTheDocument();
    });

    it("turns Outline and Show Source off while editing", async () => {
      renderStrip({ ...outlinedBody(), source: { text: "# Overview", language: "markdown" } });
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(editButton());
      await screen.findByRole("article", { name: "Editing Release Notes" });

      expect(outlineButton()).toBeDisabled();
      expect(sourceButton()).toBeDisabled();
    });

    it("asks Rust to plan the draft with the file's fingerprint on Save", async () => {
      renderStrip();
      await waitFor(() => expect(editButton()).toBeEnabled());
      await userEvent.click(editButton());
      typeAtEnd(await screen.findByRole("textbox", { name: "Body" }), " More.");

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      expect(mocked.planItemEdit).toHaveBeenCalledWith(SKILL_ID, skillDraft({}, "Collect the merged pull requests and group them by area. More."), "base-1");
      await waitFor(() => expect(useEditor.getState().review).toMatchObject({ id: "plan-1" }));
    });

    it("shows what Rust refused under the field and in a toast when saving fails", async () => {
      mocked.planItemEdit.mockRejectedValue({
        kind: "invalid",
        message: "`name`: Lowercase letters, digits and hyphens only",
        field: { path: "name", message: "Lowercase letters, digits and hyphens only" },
      });
      renderStrip();
      await waitFor(() => expect(editButton()).toBeEnabled());
      await userEvent.click(editButton());
      await screen.findByRole("article", { name: "Editing Release Notes" });

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Lowercase letters, digits and hyphens only");
      expect(useStore.getState().toasts.map((t) => t.message)).toEqual(["Can't save: Lowercase letters, digits and hyphens only"]);
      expect(screen.getByRole("button", { name: "Save" })).toBeEnabled();
    });

    it("clears the refused field's error once the next check of the draft comes back clean", async () => {
      mocked.planItemEdit.mockRejectedValue({
        kind: "invalid",
        message: "`name`: Lowercase letters, digits and hyphens only",
        field: { path: "name", message: "Lowercase letters, digits and hyphens only" },
      });
      renderStrip();
      await waitFor(() => expect(editButton()).toBeEnabled());
      await userEvent.click(editButton());
      await screen.findByRole("article", { name: "Editing Release Notes" });
      await userEvent.click(screen.getByRole("button", { name: "Save" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("Lowercase letters");

      await userEvent.clear(screen.getByRole("textbox", { name: "Name" }));
      await userEvent.type(screen.getByRole("textbox", { name: "Name" }), "release-notes");

      await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
    });

    it("shows the message of a failure that is about no field", async () => {
      mocked.planItemEdit.mockRejectedValue({ kind: "conflict", message: "The file changed since it was opened", field: null });
      renderStrip();
      await waitFor(() => expect(editButton()).toBeEnabled());
      await userEvent.click(editButton());
      await screen.findByRole("article", { name: "Editing Release Notes" });

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      await waitFor(() => expect(useStore.getState().toasts.map((t) => t.message)).toEqual(["The file changed since it was opened"]));
    });

    describe("Cancel", () => {
      it("leaves without asking when nothing was changed", async () => {
        renderStrip();
        await waitFor(() => expect(editButton()).toBeEnabled());
        await userEvent.click(editButton());
        await screen.findByRole("article", { name: "Editing Release Notes" });

        await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

        expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
        expect(await screen.findByRole("heading", { name: "Release Notes" })).toBeInTheDocument();
        expect(editButton()).toBeEnabled();
      });

      describe("with changes", () => {
        async function editThenCancel() {
          renderStrip();
          await waitFor(() => expect(editButton()).toBeEnabled());
          await userEvent.click(editButton());
          typeAtEnd(await screen.findByRole("textbox", { name: "Body" }), " More.");
          await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
        }

        it("asks before discarding them", async () => {
          await editThenCancel();

          const sheet = await screen.findByRole("alertdialog", { name: "Discard your changes?" });

          expect(sheet).toHaveTextContent("Your changes to Release Notes are lost; the file stays as it is.");
        });

        it("keeps the editor and the changes when the owner cancels the question", async () => {
          await editThenCancel();

          await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));

          expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
          expect(screen.getByRole("textbox", { name: "Body" })).toHaveTextContent("Collect the merged pull requests and group them by area. More.");
        });

        it("leaves the editor when the owner discards", async () => {
          await editThenCancel();

          await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Discard" }));

          expect(await screen.findByRole("heading", { name: "Release Notes" })).toBeInTheDocument();
          expect(screen.queryByRole("textbox", { name: "Body" })).not.toBeInTheDocument();
        });
      });
    });
  });

  describe("Outline", () => {
    it("is disabled for an item without headings", async () => {
      renderStrip({ outline: [] });
      await screen.findByRole("heading", { name: "Release Notes" });

      expect(outlineButton()).toBeDisabled();
    });

    it("opens a menu of the headings, each sub-heading moved in by its depth", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      const menu = screen.getByRole("menu", { name: "Outline" });
      expect(menu).toBeInTheDocument();
      expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Overview", "Details", "Usage"]);
      expect(screen.getByRole("menuitem", { name: "Overview" })).not.toHaveStyle({ paddingLeft: "22px" });
      expect(screen.getByRole("menuitem", { name: "Details" })).toHaveStyle({ paddingLeft: "22px" });
    });

    it("indents relative to the shallowest heading", async () => {
      renderStrip({ body: [paragraph("x")], outline: [outlineEntry(2, "a", "Alpha"), outlineEntry(3, "b", "Beta")] });
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      expect(screen.getByRole("menuitem", { name: "Alpha" })).not.toHaveStyle({ paddingLeft: "22px" });
      expect(screen.getByRole("menuitem", { name: "Beta" })).toHaveStyle({ paddingLeft: "22px" });
    });

    it("offers a search field for a long outline only", async () => {
      const many = Array.from({ length: 13 }, (_, i) => outlineEntry(1, `h${i}`, `Heading ${i}`));
      renderStrip({ body: [paragraph("x")], outline: many });
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      expect(screen.getByRole("textbox", { name: "Find a heading" })).toBeInTheDocument();
    });

    it("has no search field for a short outline", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      await userEvent.click(outlineButton());

      expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    });

    it("unfolds what hides a chosen heading and scrolls to it", async () => {
      const scrollIntoView = vi.fn();
      Element.prototype.scrollIntoView = scrollIntoView;
      renderStrip(outlinedBody());
      resetDetail({ folded: { [SKILL_ID]: { overview: true } } });
      await waitFor(() => expect(outlineButton()).toBeEnabled());
      expect(screen.queryByRole("heading", { name: titled("Details") })).not.toBeInTheDocument();

      await userEvent.click(outlineButton());
      await userEvent.click(screen.getByRole("menuitem", { name: "Details" }));

      const details = await screen.findByRole("heading", { name: titled("Details") });
      expect(scrollIntoView.mock.contexts).toContain(details);
    });

    it("switches Show Source off so the chosen heading shows", async () => {
      renderStrip({ ...outlinedBody(), source: { text: "# Overview", language: "markdown" } });
      resetDetail({ showSource: true });
      await waitFor(() => expect(outlineButton()).toBeEnabled());
      expect(screen.getByLabelText("Source")).toBeInTheDocument();

      await userEvent.click(outlineButton());
      await userEvent.click(screen.getByRole("menuitem", { name: "Usage" }));

      expect(screen.queryByLabelText("Source")).not.toBeInTheDocument();
      expect(screen.getByRole("heading", { name: titled("Usage") })).toBeInTheDocument();
      expect(sourceButton()).toHaveAttribute("aria-pressed", "false");
    });

    it("opens when the Item menu asks for the Outline of an item with headings", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      act(() => useDetail.getState().requestOutline());

      expect(await screen.findByRole("menu", { name: "Outline" })).toBeInTheDocument();
    });

    it("stays shut when the Item menu asks for the Outline of an item without headings", async () => {
      renderStrip({ outline: [] });
      await screen.findByRole("heading", { name: "Release Notes" });

      act(() => useDetail.getState().requestOutline());

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });

    it("ignores an Outline request made before it mounted", async () => {
      resetDetail({ outlineRequest: 3 });
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });

    it("closes the menu once a heading is chosen", async () => {
      renderStrip(outlinedBody());
      await waitFor(() => expect(outlineButton()).toBeEnabled());
      await userEvent.click(outlineButton());

      await userEvent.click(screen.getByRole("menuitem", { name: "Usage" }));

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(useDetail.getState().scrollRequest?.id).toBe("usage");
    });
  });

  describe("Show Source", () => {
    it("is disabled for an item without a source", async () => {
      renderStrip({ source: null });
      await screen.findByRole("heading", { name: "Release Notes" });

      expect(sourceButton()).toBeDisabled();
    });

    it("shows the raw text when clicked and the rendered body when clicked again", async () => {
      renderStrip({ body: [paragraph("Rendered text.")], source: { text: "Raw text", language: null } });
      await waitFor(() => expect(sourceButton()).toBeEnabled());
      expect(sourceButton()).toHaveAttribute("aria-pressed", "false");

      await userEvent.click(sourceButton());
      expect(sourceButton()).toHaveAttribute("aria-pressed", "true");
      expect(screen.getByLabelText("Source")).toHaveTextContent("Raw text");
      expect(screen.queryByText("Rendered text.")).not.toBeInTheDocument();

      await userEvent.click(sourceButton());
      expect(sourceButton()).toHaveAttribute("aria-pressed", "false");
      expect(screen.getByText("Rendered text.")).toBeInTheDocument();
    });
  });

  describe("Show History", () => {
    const historyButton = () => screen.getByRole("button", { name: "Show History" });

    it("opens the history of the shown row's file", async () => {
      renderStrip();

      await userEvent.click(historyButton());

      expect(useHistory.getState().file).toEqual({ path: SKILL_PATH, name: "Release Notes" });
    });

    it("is disabled for a row without a path", () => {
      renderStrip({}, row({ id: "mcp:docs", name: "docs", path: null }));

      expect(historyButton()).toBeDisabled();
    });

    it("is disabled for a folder", async () => {
      const folder = filesView().sections[0].rows.find((r) => r.id === FOLDER_ID)!;
      renderStrip({ path: FOLDER_PATH }, folder);
      await screen.findByRole("heading");

      expect(historyButton()).toBeDisabled();
    });

    it("is disabled while the row is being edited", async () => {
      renderStrip();
      await waitFor(() => expect(screen.getByRole("button", { name: "Edit" })).toBeEnabled());

      await userEvent.click(screen.getByRole("button", { name: "Edit" }));
      await screen.findByRole("article", { name: "Editing Release Notes" });

      expect(historyButton()).toBeDisabled();
    });
  });

  describe("Reveal in Finder", () => {
    it("asks Rust to show the selected row in Finder", async () => {
      renderStrip();

      await userEvent.click(revealButton());

      expect(mocked.revealInFinder).toHaveBeenCalledWith(SKILL_ID);
    });

    it("is disabled for a row without a path", () => {
      renderStrip({}, row({ id: "mcp:docs", name: "docs", path: null }));

      expect(revealButton()).toBeDisabled();
    });

    it("shows a toast when Finder can't show the file", async () => {
      mocked.revealInFinder.mockRejectedValue({ kind: "not_found", message: "No such file", field: null });
      renderStrip();

      await userEvent.click(revealButton());

      await waitFor(() => expect(useStore.getState().toasts.map((t) => t.message)).toEqual(["Could not show it in Finder: No such file"]));
    });
  });
});
