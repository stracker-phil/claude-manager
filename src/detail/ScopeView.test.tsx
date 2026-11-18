import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ScopeSummary } from "../api";
import { ScopeView } from "./ScopeView";

const scope = (patch: Partial<ScopeSummary> = {}): ScopeSummary => ({
  kind: "Source",
  title: "User",
  lead: "Your own files under the profile.",
  facts: [
    { label: "Items", value: "4" },
    { label: "Every session", value: "≈ 1.2k" },
  ],
  ...patch,
});

describe("ScopeView", () => {
  it("shows the kind line, the title and the lead", () => {
    render(<ScopeView scope={scope()} />);

    const article = within(screen.getByRole("article", { name: "User" }));
    expect(article.getByText("Source")).toBeInTheDocument();
    expect(article.getByRole("heading", { name: "User" })).toBeInTheDocument();
    expect(article.getByText("Your own files under the profile.")).toBeInTheDocument();
  });

  it("names the facts table after the kind", () => {
    render(<ScopeView scope={scope({ kind: "Type", title: "Skills" })} />);

    const table = screen.getByRole("table", { name: "Type" });
    expect(within(table).getByRole("row", { name: /^Items\s*4$/ })).toBeInTheDocument();
    expect(within(table).getByRole("row", { name: /^Every session\s*≈ 1\.2k$/ })).toBeInTheDocument();
  });

  describe("the files", () => {
    it("lists the files the items are read from", () => {
      render(<ScopeView scope={scope({ files: ["~/.claude/CLAUDE.md", "~/.claude/rules/style.md", "and 3 more"] })} />);

      const files = within(screen.getByRole("region", { name: "Files" }));
      expect(files.getByRole("heading", { name: "Files" })).toBeInTheDocument();
      expect(files.getAllByRole("listitem").map((li) => li.textContent)).toEqual([
        "~/.claude/CLAUDE.md",
        "~/.claude/rules/style.md",
        "and 3 more",
      ]);
    });

    it.each([
      ["has none", undefined],
      ["has an empty list", []],
    ])("leaves the section out when the group %s", (_, files) => {
      render(<ScopeView scope={scope({ files })} />);

      expect(screen.queryByRole("region", { name: "Files" })).not.toBeInTheDocument();
      expect(screen.queryByRole("heading", { name: "Files" })).not.toBeInTheDocument();
    });
  });
});
