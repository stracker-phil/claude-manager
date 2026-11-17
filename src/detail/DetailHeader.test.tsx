import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import type { DetailFacts, Issue } from "../api";
import { clearCommands, registerCommands } from "../commands/registry";
import { ITEM_COMMANDS } from "../commands/itemCommands";
import { resetIssues, useIssues } from "../issues/state";
import { resetList, useList } from "../list/state";
import { goToItem as demoItem } from "../test/goTo";
import { itemDetail } from "../test/itemDetail";
import { SKILL_ID, listView } from "../test/listView";
import { DetailHeader } from "./DetailHeader";

const facts = (patch: Partial<DetailFacts> = {}): DetailFacts => ({ costs: ["90 every session"], counted: true, issues: "No issues", tone: null, ...patch });

beforeEach(() => {
  clearCommands();
  resetIssues();
  resetList({ restored: true, mode: "sources", sidebar: { kind: "group", key: "user" } });
});

describe("DetailHeader", () => {
  describe("the kind line", () => {
    it("shows the short path with the full path in its tooltip", () => {
      render(
        <DetailHeader
          detail={itemDetail({ shortPath: "~/…/skills/release-notes/SKILL.md", path: "/Users/demo/.claude/skills/release-notes/SKILL.md" })}
        />,
      );

      expect(screen.getByText("~/…/skills/release-notes/SKILL.md")).toHaveAttribute("title", "/Users/demo/.claude/skills/release-notes/SKILL.md");
    });

    it("falls back to the short path as its own tooltip when there is no full path", () => {
      render(<DetailHeader detail={itemDetail({ shortPath: "docs", path: null })} />);

      expect(screen.getByText("docs")).toHaveAttribute("title", "docs");
    });

    it("leaves the path out for an item without one", () => {
      render(<DetailHeader detail={itemDetail({ shortPath: null, path: null })} />);

      expect(screen.getByText("Skill · User")).toBeInTheDocument();
      expect(screen.queryByText(/SKILL\.md/)).not.toBeInTheDocument();
    });
  });

  describe("the fact row", () => {
    it("shows each cost and the issue summary", () => {
      render(<DetailHeader detail={itemDetail({ facts: facts({ costs: ["67 every session", "687 in its own context"], issues: "No issues" }) })} />);

      expect(screen.getByText("67 every session")).toBeInTheDocument();
      expect(screen.getByText("687 in its own context")).toBeInTheDocument();
      expect(screen.getByText("No issues")).toBeInTheDocument();
    });

    it("shows nothing for an item without facts", () => {
      render(<DetailHeader detail={itemDetail({ facts: null })} />);

      expect(screen.queryByText(/every session|No issues|Not loaded/)).not.toBeInTheDocument();
    });

    it("lists the issues' messages in the summary's tooltip", () => {
      render(
        <DetailHeader
          detail={itemDetail({
            facts: facts({ issues: "2 issues", tone: "error" }),
            issues: [
              { message: "Invalid frontmatter", severity: "error", field: null },
              { message: "Broken import", severity: "warning", field: null },
            ],
          })}
        />,
      );

      expect(screen.getByText("2 issues")).toHaveAttribute("title", "Invalid frontmatter\nBroken import");
    });

    it("has no tooltip on the summary when there are no issues", () => {
      render(<DetailHeader detail={itemDetail()} />);

      expect(screen.getByText("No issues")).not.toHaveAttribute("title");
    });

    describe("the issue count", () => {
      const issues: Issue[] = [
        { message: "Unknown tool Grepp", severity: "warning", field: "allowed-tools" },
        { message: "Broken link", severity: "warning", field: "body" },
      ];
      const withIssues = () => itemDetail({ facts: facts({ issues: "2 issues", tone: "warning" }), issues });

      it("is a button when there are issues, keeping the messages as its tooltip", () => {
        render(<DetailHeader detail={withIssues()} />);

        expect(screen.getByRole("button", { name: "2 issues" })).toHaveAttribute("title", "Unknown tool Grepp\nBroken link");
      });

      it("is plain text when there are no issues", () => {
        render(<DetailHeader detail={itemDetail()} />);

        expect(screen.getByText("No issues")).toBeInTheDocument();
        expect(screen.queryByRole("button", { name: "No issues" })).not.toBeInTheDocument();
      });

      it("goes to the next issue each time it is clicked", async () => {
        registerCommands(ITEM_COMMANDS);
        const row = listView().sections[0].rows.find((r) => r.id === SKILL_ID)!;
        resetList({ restored: true, selected: SKILL_ID, selectedRow: row });
        useIssues.getState().publish(SKILL_ID, issues);
        render(<DetailHeader detail={withIssues()} />);
        const count = screen.getByRole("button", { name: "2 issues" });

        await userEvent.click(count);
        expect(useIssues.getState().request?.issue).toEqual(issues[0]);

        await userEvent.click(count);
        expect(useIssues.getState().request?.issue).toEqual(issues[1]);
      });
    });

    it.each([
      [null, "fine"],
      ["hint", "hint"],
      ["warning", "warning"],
      ["error", "error"],
    ] as const)("styles the summary by its %s tone", (tone, suffix) => {
      render(<DetailHeader detail={itemDetail({ facts: facts({ tone, issues: tone ? "1 issue" : "No issues" }) })} />);

      expect(screen.getByText(tone ? "1 issue" : "No issues")).toHaveClass(`detail-facts__issues--${suffix}`);
    });

    it("mutes the costs of an item that isn't counted", () => {
      render(<DetailHeader detail={itemDetail({ facts: facts({ costs: ["Not loaded into context"], counted: false }) })} />);

      expect(screen.getByText("Not loaded into context").parentElement).toHaveClass("detail-facts--dimmed");
    });
  });

  describe("the load reason", () => {
    it("shows why the item loads", () => {
      render(<DetailHeader detail={itemDetail({ loadReason: "Loads at session start" })} />);

      expect(screen.getByText("Loads at session start")).toBeInTheDocument();
    });

    it("shows nothing for an item without one", () => {
      render(<DetailHeader detail={itemDetail({ loadReason: null })} />);

      expect(screen.queryByText(/Its description loads/)).not.toBeInTheDocument();
    });
  });

  describe("the winner link", () => {
    const winner = () => ({ before: "Shadowed by ", label: "style", after: " (Project)", target: demoItem({ id: "rule:style-project", places: { sources: "project", types: "rule", files: "project", item: "rule:style-project", file: null } }) });

    it("shows the note with the winner as a button", () => {
      render(<DetailHeader detail={itemDetail({ winner: winner() })} />);

      expect(screen.getByRole("note")).toHaveTextContent("Shadowed by style (Project)");
      expect(screen.getByRole("button", { name: "style" })).toBeInTheDocument();
    });

    it("selects the winning item when its link is clicked", async () => {
      render(<DetailHeader detail={itemDetail({ winner: winner() })} />);

      await userEvent.click(screen.getByRole("button", { name: "style" }));

      expect(useList.getState()).toMatchObject({ selected: "rule:style-project", sidebar: { kind: "group", key: "project" } });
    });

    it("prefers the winner link over a plain state note", () => {
      render(<DetailHeader detail={itemDetail({ winner: winner(), stateNote: "Shadowed by style (Project)" })} />);

      expect(screen.getAllByRole("note")).toHaveLength(1);
      expect(screen.getByRole("button", { name: "style" })).toBeInTheDocument();
    });

    it("shows the plain state note when there is no winner", () => {
      render(<DetailHeader detail={itemDetail({ winner: null, stateNote: "Disabled in settings" })} />);

      expect(screen.getByRole("note")).toHaveTextContent("Disabled in settings");
      expect(screen.queryByRole("button")).not.toBeInTheDocument();
    });
  });
});
