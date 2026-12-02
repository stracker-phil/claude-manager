import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Modal } from "./Modal";

function renderModal() {
  const onClose = vi.fn();
  render(
    <Modal onClose={onClose} labelledBy="title">
      <h2 id="title">Release notes</h2>
      <input aria-label="Name" />
    </Modal>,
  );
  return { onClose, scrim: screen.getByRole("dialog").parentElement! };
}

describe("Modal", () => {
  it("shows its content as a dialog named by its title", () => {
    renderModal();

    expect(screen.getByRole("dialog", { name: "Release notes" })).toBeInTheDocument();
  });

  it("stays open when the scrim is pressed", async () => {
    const { onClose, scrim } = renderModal();

    await userEvent.pointer({ keys: "[MouseLeft>]", target: scrim });

    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog", { name: "Release notes" })).toBeInTheDocument();
  });

  it("closes on Escape", async () => {
    const { onClose } = renderModal();

    await userEvent.keyboard("{Escape}");

    expect(onClose).toHaveBeenCalled();
  });
});
