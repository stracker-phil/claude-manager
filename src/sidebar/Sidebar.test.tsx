import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { resetList, useList } from "../list/state";
import { listView } from "../test/listView";
import { Sidebar } from "./Sidebar";

const group = (label: string) => screen.getByRole("button", { name: new RegExp(`^${label}`) });

beforeEach(() => resetList());

describe("Sidebar", () => {
  it("lists the mode's groups with their counts", () => {
    render(<Sidebar view={listView()} />);

    expect(group("User")).toHaveTextContent("4");
    expect(group("Project")).toHaveTextContent("1");
    expect(group("acme-tools")).toHaveTextContent("2");
  });

  it("puts the plugin groups under a Plugins caption", () => {
    render(<Sidebar view={listView()} />);

    const plugins = screen.getByRole("group", { name: "Plugins" });
    expect(plugins).toHaveTextContent("Plugins");
    expect(plugins).toContainElement(group("acme-tools"));
  });

  it("shows no caption when no section has a title", () => {
    render(<Sidebar view={listView({ sidebar: [{ title: null, groups: listView().sidebar[0].groups }] })} />);

    expect(screen.queryByRole("group", { name: "Plugins" })).not.toBeInTheDocument();
  });

  it("keeps the environment, session preview and mode switch before the list has arrived", () => {
    render(<Sidebar view={undefined} />);

    expect(group("Environment")).toBeInTheDocument();
    expect(group("Session Preview")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sources" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^User/ })).not.toBeInTheDocument();
  });

  it("marks the group that is clicked as current", async () => {
    render(<Sidebar view={listView()} />);

    await userEvent.click(group("Project"));

    expect(group("Project")).toHaveAttribute("aria-current", "true");
    expect(group("User")).not.toHaveAttribute("aria-current");
  });

  it("clears the selection when Environment is clicked", async () => {
    resetList({ sidebar: { kind: "group", key: "user" }, selected: "claude-md:user" });
    render(<Sidebar view={listView()} />);

    await userEvent.click(group("Environment"));

    expect(group("Environment")).toHaveAttribute("aria-current", "true");
    expect(group("User")).not.toHaveAttribute("aria-current");
    expect(useList.getState().selected).toBeNull();
  });

  it("selects the session preview", async () => {
    render(<Sidebar view={listView()} />);

    await userEvent.click(group("Session Preview"));

    expect(group("Session Preview")).toHaveAttribute("aria-current", "true");
  });

  it("shows the current mode as pressed and switches mode on click", async () => {
    render(<Sidebar view={listView()} />);
    expect(screen.getByRole("button", { name: "Sources" })).toHaveAttribute("aria-pressed", "true");

    await userEvent.click(screen.getByRole("button", { name: "Files" }));

    expect(screen.getByRole("button", { name: "Files" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "Sources" })).toHaveAttribute("aria-pressed", "false");
  });
});
