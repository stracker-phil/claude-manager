import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts } from "../components/Toasts";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { SESSION_ID, answerEntry, compactionEntry, promptEntry, sessionDetail, toolEntry } from "../test/sessions";
import { SessionView } from "./SessionView";

const mocked = vi.mocked(api, true);

function renderView(id = SESSION_ID) {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <SessionView id={id} />
      <Toasts />
    </QueryClientProvider>,
  );
}

const showing = (patch: Parameters<typeof sessionDetail>[0] = {}) => mocked.sessionDetail.mockImplementation(async (id: string) => sessionDetail({ id, ...patch }));
const article = () => screen.findByRole("article", { name: "Session" });
const conversation = async () => within(await screen.findByRole("region", { name: "Conversation" }));

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  showing();
});

describe("SessionView", () => {
  it("renders nothing before the session is read", () => {
    mocked.sessionDetail.mockReturnValue(new Promise(() => {}));

    renderView();

    expect(screen.queryByRole("article")).not.toBeInTheDocument();
  });

  it("asks Rust for the session by its id", async () => {
    renderView("session-other");

    await article();

    expect(mocked.sessionDetail).toHaveBeenCalledWith("session-other");
  });

  it("shows the kind, title and when of the session", async () => {
    renderView();

    const view = within(await article());

    expect(view.getByText("Session")).toBeInTheDocument();
    expect(view.getByRole("heading", { name: "Tidy the release notes" })).toBeInTheDocument();
    expect(view.getByText("Tue 3 Mar, 14:05 · 42 min")).toBeInTheDocument();
  });

  describe("resuming", () => {
    it("resumes the session in Claude Code when its button is clicked", async () => {
      renderView();

      await userEvent.click(await screen.findByRole("button", { name: "Resume in Claude Code" }));

      expect(mocked.resumeSession).toHaveBeenCalledWith(SESSION_ID);
    });

    it("shows an error toast when resuming fails", async () => {
      mocked.resumeSession.mockRejectedValue({ kind: "io", message: "Terminal not found", code: null });
      renderView();

      await userEvent.click(await screen.findByRole("button", { name: "Resume in Claude Code" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Could not resume the session: Terminal not found");
    });
  });

  it("lists the facts as rows of the Facts table", async () => {
    renderView();

    const facts = await screen.findByRole("table", { name: "Facts" });

    expect(within(facts).getByRole("row", { name: /^Model\s*claude-opus-5-5$/ })).toBeInTheDocument();
    expect(within(facts).getByRole("row", { name: /^Messages\s*12$/ })).toBeInTheDocument();
  });

  describe("the session start", () => {
    it("shows its total and what the session started with", async () => {
      renderView();

      const start = within(await screen.findByRole("region", { name: "Session start" }));

      expect(start.getByText("≈ 15.9k")).toBeInTheDocument();
      const rows = start.getAllByRole("listitem");
      expect(rows).toHaveLength(2);
      expect(rows[0]).toHaveTextContent(/Claude Code\s*14k/);
      expect(rows[1]).toHaveTextContent(/Context files\s*1\.9k/);
    });

    it("says the log doesn't show it when no start was measured", async () => {
      showing({ start: [] });

      renderView();

      expect(await screen.findByText("The log doesn't show what this session started with.")).toBeInTheDocument();
      expect(screen.queryByRole("region", { name: "Session start" })).not.toBeInTheDocument();
    });
  });

  describe("the conversation", () => {
    it("shows prompts and answers in order", async () => {
      renderView();

      const entries = (await conversation()).getAllByRole("listitem");

      expect(entries.map((entry) => entry.textContent)).toEqual(["Shorten the release notes.", "I shortened them to three bullets."]);
    });

    it("marks a compaction with the size it happened at, and plainly without one", async () => {
      showing({ entries: [promptEntry("Go on."), compactionEntry("236k"), compactionEntry(""), answerEntry("Done.")] });

      renderView();

      const separators = (await conversation()).getAllByRole("separator");
      expect(separators.map((s) => s.textContent)).toEqual(["Compacted at 236k", "Compacted"]);
    });

    it("shows a tool call as a collapsed line and its result once it is clicked", async () => {
      showing({ entries: [toolEntry("Read", "docs/style.md", "# Style\nKeep headings short.")] });
      renderView();
      const call = await (await conversation()).findByRole("button", { name: /^Read/ });
      expect(call).toHaveAttribute("aria-expanded", "false");
      expect(call).toHaveTextContent("docs/style.md");
      expect(screen.queryByText(/Keep headings short\./)).not.toBeInTheDocument();

      await userEvent.click(call);

      expect(call).toHaveAttribute("aria-expanded", "true");
      expect(screen.getByText(/Keep headings short\./)).toBeInTheDocument();
    });

    it("hides the result again on a second click", async () => {
      showing({ entries: [toolEntry("Read", "docs/style.md", "Keep headings short.")] });
      renderView();
      const call = await (await conversation()).findByRole("button", { name: /^Read/ });

      await userEvent.click(call);
      await userEvent.click(call);

      expect(call).toHaveAttribute("aria-expanded", "false");
      expect(screen.queryByText("Keep headings short.")).not.toBeInTheDocument();
    });

    it("disables a tool call that came back without a result", async () => {
      showing({ entries: [toolEntry("Bash", "bun run build", "")] });

      renderView();

      expect(await (await conversation()).findByRole("button", { name: /^Bash/ })).toBeDisabled();
    });

    it("shows what the log left out as a note", async () => {
      showing({ leftOut: "The first 40 messages are left out." });

      renderView();

      expect(await screen.findByText("The first 40 messages are left out.")).toBeInTheDocument();
    });
  });

  it("shows no left-out note when the log is complete", async () => {
    renderView();

    await article();

    expect(screen.queryByText(/left out/)).not.toBeInTheDocument();
  });
});
