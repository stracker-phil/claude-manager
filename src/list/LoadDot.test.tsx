import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { LoadDot, LoadLegend } from "./LoadDot";

describe("LoadDot", () => {
  it.each([
    ["everySession", "Every session"],
    ["whenUsed", "When used"],
  ] as const)("names a %s file's load as %s", (load, name) => {
    render(<LoadDot load={load} />);

    expect(screen.getByRole("img", { name })).toHaveAttribute("title", name);
  });
});

describe("LoadLegend", () => {
  it("explains both dots", () => {
    render(<LoadLegend />);

    const legend = screen.getByLabelText("Legend");
    expect(within(legend).getByText("Every session")).toBeInTheDocument();
    expect(within(legend).getByText("When used")).toBeInTheDocument();
  });
});
