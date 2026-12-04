import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Switch } from "./Switch";

describe("Switch", () => {
  it.each([
    [true, true],
    [false, false],
  ])("shows %s as the checked state of a switch named by its label", (on, checked) => {
    render(<Switch on={on} label="Auto Compact" onChange={() => {}} />);

    const toggle = screen.getByRole("switch", { name: "Auto Compact" });

    if (checked) expect(toggle).toBeChecked();
    else expect(toggle).not.toBeChecked();
  });

  it("asks for the opposite state when clicked", async () => {
    const onChange = vi.fn();
    render(<Switch on label="Auto Compact" onChange={onChange} />);

    await userEvent.click(screen.getByRole("switch"));

    expect(onChange).toHaveBeenCalledWith(false);
  });

  it("is live, not read-only, when it has a handler", () => {
    render(<Switch on label="Auto Compact" onChange={() => {}} />);

    const toggle = screen.getByRole("switch");

    expect(toggle).toBeEnabled();
    expect(toggle).not.toHaveAttribute("aria-readonly");
  });

  it("is read-only and does nothing when it has no handler", async () => {
    render(<Switch on={false} label="Auto Compact" />);
    const toggle = screen.getByRole("switch");

    await userEvent.click(toggle);

    expect(toggle).toBeDisabled();
    expect(toggle).toHaveAttribute("aria-readonly", "true");
    expect(toggle).not.toBeChecked();
  });
});
