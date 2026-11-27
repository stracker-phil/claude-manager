import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { OLDER_SESSION_ID, SESSION_ID, sessionList } from "../test/sessions";
import { SessionList, SessionsStrip } from "./SessionList";
import { useSessions } from "./state";

const mocked = vi.mocked(api, true);

function renderWithQueries(ui: ReactElement) {
  return render(<QueryClientProvider client={createQueryClient()}>{ui}</QueryClientProvider>);
}

const listbox = () => screen.findByRole("listbox", { name: "Sessions" });
const option = (name: string) => screen.findByRole("option", { name });
const selectedOptions = () => screen.getAllByRole("option", { selected: true }).map((o) => o.getAttribute("aria-label"));

beforeEach(() => {
  vi.clearAllMocks();
  useSessions.setState({ session: null });
  mocked.sessionList.mockImplementation(async () => sessionList());
});

describe("SessionsStrip", () => {
  it("counts the past sessions and explains how long they are kept in the tooltip", async () => {
    renderWithQueries(<SessionsStrip />);

    expect(screen.getByText("Sessions")).toBeInTheDocument();
    expect(await screen.findByText("2 past sessions")).toHaveAttribute("title", "Claude Code keeps session logs for 30 days.");
  });

  it("says 1 past session in the singular", async () => {
    mocked.sessionList.mockImplementation(async () => sessionList({ rows: sessionList().rows.slice(0, 1) }));

    renderWithQueries(<SessionsStrip />);

    expect(await screen.findByText("1 past session")).toBeInTheDocument();
  });

  it("counts 0 past sessions for a project without logs", async () => {
    mocked.sessionList.mockImplementation(async () => sessionList({ rows: [] }));

    renderWithQueries(<SessionsStrip />);

    expect(await screen.findByText("0 past sessions")).toBeInTheDocument();
  });
});

describe("SessionList", () => {
  it("lists the Preview first, selected, and then the past sessions with their figures", async () => {
    renderWithQueries(<SessionList />);

    const titled = await option("Tidy the release notes");
    const names = within(await listbox()).getAllByRole("option").map((o) => o.getAttribute("aria-label"));
    expect(names).toEqual(["Preview", "Tidy the release notes", "Fix the broken link check"]);
    expect(selectedOptions()).toEqual(["Preview"]);
    expect(titled).toHaveTextContent("Tue 3 Mar, 14:05 · 42 min");
    expect(titled).toHaveTextContent("≈ 52k");
    expect(screen.getByRole("option", { name: "Fix the broken link check" })).toHaveTextContent("Mon 2 Mar, 09:30");
    expect(screen.getByRole("option", { name: "Fix the broken link check" })).not.toHaveTextContent("·");
  });

  it("titles the sessions with a Past sessions header that counts them", async () => {
    renderWithQueries(<SessionList />);

    await option("Tidy the release notes");

    expect(screen.getByText("Past sessions").parentElement).toHaveTextContent("Past sessions2");
  });

  it("keeps the Preview and says there are no logs for a project without sessions", async () => {
    mocked.sessionList.mockImplementation(async () => sessionList({ rows: [] }));

    renderWithQueries(<SessionList />);

    expect(await screen.findByText("No session logs for this project yet.")).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Preview" })).toHaveAttribute("aria-selected", "true");
  });

  it("shows the Preview and no empty text before the list has been read", () => {
    mocked.sessionList.mockReturnValue(new Promise(() => {}));

    renderWithQueries(<SessionList />);

    expect(screen.getByRole("option", { name: "Preview" })).toBeInTheDocument();
    expect(screen.queryByText("No session logs for this project yet.")).not.toBeInTheDocument();
  });

  describe("selecting", () => {
    it("selects the clicked session and deselects the Preview", async () => {
      renderWithQueries(<SessionList />);

      await userEvent.click(await option("Fix the broken link check"));

      expect(selectedOptions()).toEqual(["Fix the broken link check"]);
      expect(useSessions.getState().session).toBe(OLDER_SESSION_ID);
    });

    it("goes back to the Preview when it is clicked", async () => {
      useSessions.setState({ session: SESSION_ID });
      renderWithQueries(<SessionList />);

      await userEvent.click(screen.getByRole("option", { name: "Preview" }));

      expect(selectedOptions()).toEqual(["Preview"]);
      expect(useSessions.getState().session).toBeNull();
    });

    it("moves down from the Preview through the sessions with the arrow keys and stops at the last", async () => {
      renderWithQueries(<SessionList />);
      await option("Tidy the release notes");
      (await listbox()).focus();

      await userEvent.keyboard("{ArrowDown}");
      expect(selectedOptions()).toEqual(["Tidy the release notes"]);
      await userEvent.keyboard("{ArrowDown}");
      expect(selectedOptions()).toEqual(["Fix the broken link check"]);
      await userEvent.keyboard("{ArrowDown}");
      expect(selectedOptions()).toEqual(["Fix the broken link check"]);
    });

    it("moves up to the Preview with the arrow key and stays there", async () => {
      useSessions.setState({ session: SESSION_ID });
      renderWithQueries(<SessionList />);
      await option("Tidy the release notes");
      (await listbox()).focus();

      await userEvent.keyboard("{ArrowUp}");
      expect(selectedOptions()).toEqual(["Preview"]);
      await userEvent.keyboard("{ArrowUp}");
      expect(selectedOptions()).toEqual(["Preview"]);
    });
  });

  describe("scrolling the selection into view", () => {
    const scrolled: Element[] = [];

    beforeEach(() => {
      scrolled.length = 0;
      Element.prototype.scrollIntoView = function (this: Element) {
        scrolled.push(this);
      };
    });

    afterEach(() => {
      // @ts-expect-error jsdom has no scrollIntoView; removing the stub restores that
      delete Element.prototype.scrollIntoView;
    });

    it("scrolls the newly selected row into view when the selection moves with ArrowDown", async () => {
      renderWithQueries(<SessionList />);
      const next = await option("Tidy the release notes");
      (await listbox()).focus();
      scrolled.length = 0;

      await userEvent.keyboard("{ArrowDown}");

      expect(scrolled).toEqual([next]);
    });
  });

  it("falls back to the Preview when the selected session is no longer listed", async () => {
    useSessions.setState({ session: "session-of-another-project" });

    renderWithQueries(<SessionList />);

    await waitFor(() => expect(screen.getByRole("option", { name: "Preview" })).toHaveAttribute("aria-selected", "true"));
    expect(useSessions.getState().session).toBeNull();
  });

  it("keeps a selected session while the list has not been read yet", () => {
    mocked.sessionList.mockReturnValue(new Promise(() => {}));
    useSessions.setState({ session: SESSION_ID });

    renderWithQueries(<SessionList />);

    expect(useSessions.getState().session).toBe(SESSION_ID);
  });
});
