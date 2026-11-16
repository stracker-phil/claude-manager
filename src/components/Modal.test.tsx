import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { Modal } from "./Modal";

function Host() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open
      </button>
      {open && (
        <Modal role="alertdialog" labelledBy="t" onClose={() => setOpen(false)}>
          <h2 id="t">Remove it?</h2>
          <button type="button">First</button>
          <button type="button">Last</button>
        </Modal>
      )}
    </>
  );
}

describe("Modal", () => {
  it("focuses its first control when it opens", async () => {
    render(<Host />);

    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    expect(screen.getByRole("alertdialog", { name: "Remove it?" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "First" })).toHaveFocus();
  });

  it("closes on Escape and returns focus to the opener", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open" })).toHaveFocus();
  });

  it("returns the focus to the list when the opener is gone", async () => {
    function MenuRowHost() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <div role="listbox" aria-label="Items" tabIndex={0} />
          {!open && (
            <button type="button" onClick={() => setOpen(true)}>
              Menu row
            </button>
          )}
          {open && (
            <Modal labelledBy="t" onClose={() => setOpen(false)}>
              <h2 id="t">Rename</h2>
              <button type="button">Save</button>
            </Modal>
          )}
        </>
      );
    }
    render(<MenuRowHost />);
    await userEvent.click(screen.getByRole("button", { name: "Menu row" }));

    await userEvent.keyboard("{Escape}");
    await act(() => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("listbox", { name: "Items" })).toHaveFocus();
  });

  it("closes when the scrim is pressed", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.pointer({ keys: "[MouseLeft]", target: screen.getByRole("alertdialog").parentElement as HTMLElement });

    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  it("stays open when the sheet itself is pressed", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.click(screen.getByRole("heading", { name: "Remove it?" }));

    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
  });

  it("adds its className to the sheet", () => {
    render(
      <Modal labelledBy="t" className="wide-sheet" onClose={() => {}}>
        <h2 id="t">Wide</h2>
      </Modal>,
    );

    expect(screen.getByRole("dialog", { name: "Wide" })).toHaveClass("dialog", "sheet", "wide-sheet");
  });

  it("keeps Tab inside, wrapping from the last control to the first and back", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Last" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "First" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("button", { name: "Last" })).toHaveFocus();
  });
});
