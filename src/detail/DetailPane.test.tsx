import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { resetList } from "../list/state";
import { SKILL_ID, listView, row, section } from "../test/listView";
import { DetailPane } from "./DetailPane";

const SELECT_HINT = "Select an item to see what it loads and what it costs.";
const skill = () => listView().sections[0].rows.find((r) => r.id === SKILL_ID)!;

beforeEach(() => resetList());

describe("DetailPane", () => {
  it("shows the selected row's name and detail while the list shows it", () => {
    resetList({ selected: SKILL_ID, selectedRow: skill() });

    render(<DetailPane view={listView()} />);

    expect(screen.getByRole("heading", { name: "Release Notes" })).toBeInTheDocument();
    expect(screen.getByText("release-notes")).toBeInTheDocument();
  });

  it("asks for a selection when the selected row is no longer in the list", () => {
    resetList({ selected: SKILL_ID, selectedRow: skill() });

    render(<DetailPane view={listView({ sections: [section({ rows: [row({ id: "other", name: "Other" })] })] })} />);

    expect(screen.queryByRole("heading")).not.toBeInTheDocument();
    expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
  });

  it("asks for a selection when nothing is selected", () => {
    render(<DetailPane view={listView()} />);

    expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
  });

  it("asks for a selection before the list has arrived", () => {
    resetList({ selected: SKILL_ID, selectedRow: skill() });

    render(<DetailPane view={undefined} />);

    expect(screen.getByText(SELECT_HINT)).toBeInTheDocument();
  });

  it("describes the session preview while it is selected", () => {
    resetList({ sidebar: { kind: "sessionPreview" } });

    render(<DetailPane view={listView()} />);

    expect(screen.getByText("What a new session starts with, in order, shows here.")).toBeInTheDocument();
  });
});
