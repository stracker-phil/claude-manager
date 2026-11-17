import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ListRow } from "../api";
import { row } from "../test/listView";
import { ListRowView } from "./ListRowView";

const renderRow = (patch: Partial<ListRow>, selected = false) =>
  render(<ListRowView row={row(patch)} selected={selected} folded={false} onSelect={vi.fn()} onToggleFold={vi.fn()} onContextMenu={vi.fn()} />);

const option = () => screen.getByRole("option");

describe("ListRowView", () => {
  describe("the second line", () => {
    it.each(["item", "file"] as const)("shows a %s row's description", (kind) => {
      renderRow({ kind, description: "Drafts release notes" });

      expect(screen.getByText("Drafts release notes")).toBeInTheDocument();
    });

    it.each(["import", "folder"] as const)("leaves a %s row at one line", (kind) => {
      renderRow({ kind, description: "Not shown" });

      expect(screen.queryByText("Not shown")).not.toBeInTheDocument();
    });

    it("marks a warning", () => {
      renderRow({ description: "claude.ai connector · failed", warning: true });

      expect(screen.getByText("claude.ai connector · failed")).toHaveClass("list-row__description--warning");
    });

    it("does not mark a plain description as a warning", () => {
      renderRow({ description: "Drafts release notes" });

      expect(screen.getByText("Drafts release notes")).not.toHaveClass("list-row__description--warning");
    });
  });

  describe("the load dot", () => {
    it.each([
      ["everySession", "Every session"],
      ["whenUsed", "When used"],
    ] as const)("shows a %s file as %s", (load, name) => {
      renderRow({ kind: "file", load });

      expect(screen.getByRole("img", { name })).toBeInTheDocument();
    });

    it("shows no dot for a row without a load", () => {
      renderRow({ kind: "file" });

      expect(screen.queryByRole("img")).not.toBeInTheDocument();
    });
  });

  describe("the cost when used", () => {
    it("shows it below the figure on the selected row", () => {
      renderRow({ figure: "≈ 90", whenUsed: "+1.2k when used" }, true);

      const figure = screen.getByText("≈ 90");
      const whenUsed = screen.getByText("+1.2k when used");
      expect(figure.compareDocumentPosition(whenUsed) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("hides it on a row that is not selected", () => {
      renderRow({ figure: "≈ 90", whenUsed: "+1.2k when used" });

      expect(screen.queryByText("+1.2k when used")).not.toBeInTheDocument();
    });

    it("shows nothing extra on a selected row without one", () => {
      renderRow({ figure: "≈ 90", whenUsed: null }, true);

      expect(screen.queryByText(/when used/)).not.toBeInTheDocument();
    });
  });

  describe("the accessible description", () => {
    it.each([
      ["release-notes", "Drafts release notes", "release-notes · Drafts release notes"],
      ["", "Drafts release notes", "Drafts release notes"],
      ["release-notes", "", "release-notes"],
    ])("reads detail %j and description %j as %j", (detail, description, expected) => {
      renderRow({ detail, description });

      expect(option()).toHaveAttribute("aria-description", expected);
    });

    it("has none for a row with neither", () => {
      renderRow({ detail: "", description: "" });

      expect(option()).not.toHaveAttribute("aria-description");
    });
  });
});
