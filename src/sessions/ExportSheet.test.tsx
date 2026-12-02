import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ExportRequest, type TurnBlock } from "../api";
import { MenuHost, Toasts } from "@burrow/ui";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { EXPORT_PATH, SESSION_ID, compaction, exportPreview, turn } from "../test/sessions";
import { ExportSheet } from "./ExportSheet";
import { useSessions } from "./state";

const mocked = vi.mocked(api, true);
const writeText = vi.mocked(navigator.clipboard.writeText);

const TURNS: TurnBlock[] = [
  turn({ prompt: "Fix the flaky sync test\nand keep it short" }),
  compaction("236k"),
  turn({ prompt: "Now the changelog" }),
  turn({ prompt: null }),
];

const REQUEST: ExportRequest = {
  id: SESSION_ID,
  format: "markdown",
  level: "story",
  first: 0,
  last: 3,
  hidden: [],
  redaction: { home: true, secrets: true, results: true },
};

const FILE_NAME = "tidy-the-release-notes.md";

async function renderSheet(turns = TURNS) {
  const onClose = vi.fn();
  render(
    <QueryClientProvider client={createQueryClient()}>
      <ExportSheet id={SESSION_ID} turns={turns} onClose={onClose} />
      <Toasts />
      <MenuHost />
    </QueryClientProvider>,
  );
  await screen.findByText(FILE_NAME);
  return onClose;
}

const sheet = () => within(screen.getByRole("dialog", { name: "Export Session" }));
const group = (name: string) => within(sheet().getByRole("group", { name }));
const pickTurn = async (picker: string, label: string) => {
  await userEvent.click(sheet().getByRole("button", { name: picker }));
  await userEvent.click(await screen.findByRole("menuitemradio", { name: label }));
};
const chosenTurn = async (picker: string) => {
  await userEvent.click(sheet().getByRole("button", { name: picker }));
  const name = (await screen.findByRole("menuitemradio", { checked: true })).textContent;
  await userEvent.keyboard("{Escape}");
  return name;
};
const requested = (part: Partial<ExportRequest>) =>
  waitFor(() => expect(mocked.sessionExportPreview).toHaveBeenLastCalledWith({ ...REQUEST, ...part }));

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  useSessions.setState({ level: "story" });
  mocked.sessionExportPreview.mockImplementation(async (request: ExportRequest) => exportPreview(request));
  mocked.saveSessionExport.mockResolvedValue(EXPORT_PATH);
  writeText.mockResolvedValue(undefined);
});

describe("ExportSheet", () => {
  it("asks for a Markdown preview of the whole session with everything left out", async () => {
    await renderSheet();

    expect(mocked.sessionExportPreview).toHaveBeenCalledWith(REQUEST);
  });

  it("starts at the detail level the reader is on", async () => {
    useSessions.setState({ level: "full" });

    await renderSheet();

    expect(mocked.sessionExportPreview).toHaveBeenCalledWith({ ...REQUEST, level: "full" });
    expect(group("Detail").getByRole("button", { name: "Full" })).toHaveAttribute("aria-pressed", "true");
  });

  it("shows the Markdown in the preview and the file name", async () => {
    await renderSheet();

    expect(within(sheet().getByLabelText("Preview")).getByText(/# Tidy the release notes/)).toBeInTheDocument();
    expect(sheet().queryByRole("img")).not.toBeInTheDocument();
  });

  describe("choosing a format", () => {
    it.each([
      ["HTML", "html"],
      ["SVG", "svg"],
      ["PNG", "png"],
    ])("shows an image preview and asks again when %s is chosen", async (label, format) => {
      await renderSheet();

      await userEvent.click(group("Format").getByRole("button", { name: label }));

      expect(await sheet().findByRole("img", { name: "Preview of the exported session" })).toBeInTheDocument();
      expect(group("Format").getByRole("button", { name: label })).toHaveAttribute("aria-pressed", "true");
      await requested({ format: format as ExportRequest["format"] });
      expect(sheet().queryByText(/# Tidy the release notes/)).not.toBeInTheDocument();
    });
  });

  describe("changing what is exported", () => {
    it("asks again with the chosen detail", async () => {
      await renderSheet();

      await userEvent.click(group("Detail").getByRole("button", { name: "Steps" }));

      await requested({ level: "steps" });
    });

    it.each([
      ["Home folder as ~", "home"],
      ["Email addresses and tokens", "secrets"],
      ["Tool results", "results"],
    ])("asks again with %s no longer left out when its box is unchecked", async (label, key) => {
      await renderSheet();
      const box = sheet().getByRole("checkbox", { name: label });
      expect(box).toBeChecked();

      await userEvent.click(box);

      expect(box).not.toBeChecked();
      await requested({ redaction: { ...REQUEST.redaction, [key]: false } });
    });

    it("lists every block of the range with its first line of the prompt", async () => {
      await renderSheet();

      const boxes = within(sheet().getByRole("list", { name: "Turns to include" })).getAllByRole("checkbox");

      expect(boxes.map((box) => box.closest("label")?.textContent)).toEqual([
        "1 · Fix the flaky sync test",
        "2 · Compacted at 236k",
        "3 · Now the changelog",
        "4 · Continued",
      ]);
      boxes.forEach((box) => expect(box).toBeChecked());
    });

    it("asks again with the block hidden when its box is unchecked, and shown again when it is checked", async () => {
      await renderSheet();
      const box = sheet().getByRole("checkbox", { name: "3 · Now the changelog" });

      await userEvent.click(box);

      expect(box).not.toBeChecked();
      await requested({ hidden: [2] });

      await userEvent.click(box);

      expect(box).toBeChecked();
    });

    it("narrows the list of blocks to the chosen range", async () => {
      await renderSheet();

      await pickTurn("First turn", "2 · Compacted at 236k");
      await pickTurn("Last turn", "3 · Now the changelog");

      await requested({ first: 1, last: 2 });
      const list = within(sheet().getByRole("list", { name: "Turns to include" }));
      expect(list.getAllByRole("checkbox")).toHaveLength(2);
      expect(list.queryByRole("checkbox", { name: "1 · Fix the flaky sync test" })).not.toBeInTheDocument();
    });

    it("pushes the last turn up when the first is chosen after it", async () => {
      await renderSheet();
      await pickTurn("Last turn", "2 · Compacted at 236k");
      await requested({ last: 1 });

      await pickTurn("First turn", "4 · Continued");

      await requested({ first: 3, last: 3 });
      expect(await chosenTurn("Last turn")).toBe("4 · Continued");
    });

    it("pulls the first turn down when the last is chosen before it", async () => {
      await renderSheet();
      await pickTurn("First turn", "3 · Now the changelog");
      await requested({ first: 2 });

      await pickTurn("Last turn", "2 · Compacted at 236k");

      await requested({ first: 1, last: 1 });
      expect(await chosenTurn("First turn")).toBe("2 · Compacted at 236k");
    });
  });

  describe("the preview's note and refusal", () => {
    it("shows the note that came with the preview", async () => {
      mocked.sessionExportPreview.mockImplementation(async (request: ExportRequest) =>
        exportPreview(request, { note: "The card shows only the first 40 lines." }),
      );

      await renderSheet();

      expect(sheet().getByText("The card shows only the first 40 lines.")).toBeInTheDocument();
    });

    it("disables Save… when saving would be refused", async () => {
      mocked.sessionExportPreview.mockImplementation(async (request: ExportRequest) => exportPreview(request, { refused: true }));

      await renderSheet();

      expect(sheet().getByRole("button", { name: "Save…" })).toBeDisabled();
    });

    it("enables Save… for an accepted preview", async () => {
      await renderSheet();

      expect(sheet().getByRole("button", { name: "Save…" })).toBeEnabled();
    });
  });

  describe("while the preview of a changed request loads", () => {
    it("disables Copy and Save… until the new preview arrives", async () => {
      await renderSheet();
      let arrive: (preview: ReturnType<typeof exportPreview>) => void = () => {};
      mocked.sessionExportPreview.mockImplementationOnce(() => new Promise((resolve) => (arrive = resolve)));

      await userEvent.click(group("Detail").getByRole("button", { name: "Steps" }));

      await waitFor(() => expect(sheet().getByRole("button", { name: "Copy" })).toBeDisabled());
      expect(sheet().getByRole("button", { name: "Save…" })).toBeDisabled();
      expect(sheet().getByText(/# Tidy the release notes/)).toBeInTheDocument();

      arrive(exportPreview({ ...REQUEST, level: "steps" }, { text: "# Tidy the release notes\n\nWith steps." }));

      await sheet().findByText(/With steps\./);
      expect(sheet().getByRole("button", { name: "Copy" })).toBeEnabled();
      expect(sheet().getByRole("button", { name: "Save…" })).toBeEnabled();
    });
  });

  describe("copying", () => {
    it("writes the Markdown to the clipboard and says so in a toast", async () => {
      mocked.sessionExportPreview.mockImplementation(async (request: ExportRequest) =>
        exportPreview(request, { text: "# Tidy the release notes\n\nDone." }),
      );
      await renderSheet();

      await userEvent.click(sheet().getByRole("button", { name: "Copy" }));

      expect(writeText).toHaveBeenCalledWith("# Tidy the release notes\n\nDone.");
      expect(await screen.findByText("Copied the Markdown")).toBeInTheDocument();
    });

    it("shows an error toast when the clipboard refuses", async () => {
      writeText.mockRejectedValue(new Error("denied"));
      await renderSheet();

      await userEvent.click(sheet().getByRole("button", { name: "Copy" }));

      expect(await screen.findByText("Could not copy the Markdown")).toBeInTheDocument();
    });

    it("is disabled for the image formats", async () => {
      await renderSheet();

      await userEvent.click(group("Format").getByRole("button", { name: "HTML" }));

      await sheet().findByRole("img", { name: "Preview of the exported session" });
      expect(sheet().getByRole("button", { name: "Copy" })).toBeDisabled();
    });
  });

  describe("saving", () => {
    it("saves the request as it stands, says where it went and closes", async () => {
      const onClose = await renderSheet();
      await userEvent.click(sheet().getByRole("checkbox", { name: "Tool results" }));
      await requested({ redaction: { home: true, secrets: true, results: false } });

      await userEvent.click(sheet().getByRole("button", { name: "Save…" }));

      expect(mocked.saveSessionExport).toHaveBeenCalledWith({ ...REQUEST, redaction: { home: true, secrets: true, results: false } });
      expect(await screen.findByText(`Exported to ${EXPORT_PATH}`)).toBeInTheDocument();
      expect(onClose).toHaveBeenCalled();
    });

    it("stays open without a toast when the save dialog is cancelled", async () => {
      mocked.saveSessionExport.mockResolvedValue(null);
      const onClose = await renderSheet();

      await userEvent.click(sheet().getByRole("button", { name: "Save…" }));

      await waitFor(() => expect(mocked.saveSessionExport).toHaveBeenCalled());
      expect(onClose).not.toHaveBeenCalled();
      expect(screen.queryByText(/Exported to/)).not.toBeInTheDocument();
      expect(sheet().getByRole("button", { name: "Save…" })).toBeEnabled();
    });

    it("shows an error toast and stays open when saving fails", async () => {
      mocked.saveSessionExport.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      const onClose = await renderSheet();

      await userEvent.click(sheet().getByRole("button", { name: "Save…" }));

      expect(await screen.findByText("Could not export the session: Disk full")).toBeInTheDocument();
      expect(onClose).not.toHaveBeenCalled();
    });
  });

  describe("closing", () => {
    it("closes when Cancel is clicked", async () => {
      const onClose = await renderSheet();

      await userEvent.click(sheet().getByRole("button", { name: "Cancel" }));

      expect(onClose).toHaveBeenCalled();
    });

    it("closes on Escape", async () => {
      const onClose = await renderSheet();

      await userEvent.keyboard("{Escape}");

      expect(onClose).toHaveBeenCalled();
    });
  });
});
