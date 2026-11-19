import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts } from "../components/Toasts";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { SESSION_ID, answerEntry, compaction, sessionDetail, toolEntry, turn } from "../test/sessions";
import { SessionView } from "./SessionView";
import { useSessions } from "./state";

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
  useSessions.setState({ level: "story" });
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
    const ACTIVITY = "Read 2 files · ran 1 command";
    const worked = (patch: Parameters<typeof turn>[0] = {}) =>
      turn({
        activity: ACTIVITY,
        steps: [answerEntry("Let me look at the style guide."), toolEntry("Read", "docs/style.md", "# Style\nKeep headings short.")],
        ...patch,
      });

    it("shows prompts and answers in order", async () => {
      renderView();

      const entries = (await conversation()).getAllByRole("listitem");

      expect(entries.map((entry) => entry.textContent)).toEqual(["Shorten the release notes.", "I shortened them to three bullets."]);
    });

    it("marks a compaction with the size it happened at, and plainly without one", async () => {
      showing({ turns: [turn({ prompt: "Go on." }), compaction("236k"), compaction(""), turn({ prompt: null, answer: "Done." })] });

      renderView();

      const separators = (await conversation()).getAllByRole("separator");
      expect(separators.map((s) => s.textContent)).toEqual(["Compacted at 236k", "Compacted"]);
    });

    it("shows no prompt for a turn that continues an earlier session", async () => {
      showing({ turns: [turn({ prompt: null, answer: "Picking up where we left off." })] });

      renderView();

      const entries = (await conversation()).getAllByRole("listitem");
      expect(entries.map((entry) => entry.textContent)).toEqual(["Picking up where we left off."]);
    });

    it("shows no answer for a turn that ended in a tool call", async () => {
      showing({ turns: [turn({ answer: null })] });

      renderView();

      const entries = (await conversation()).getAllByRole("listitem");
      expect(entries.map((entry) => entry.textContent)).toEqual(["Shorten the release notes."]);
    });

    describe("in Story", () => {
      it("shows the prompt, the activity line and the answer, but not the steps", async () => {
        showing({ turns: [worked()] });

        renderView();

        const view = await conversation();
        expect(view.getByText("Shorten the release notes.")).toBeInTheDocument();
        expect(view.getByRole("button", { name: ACTIVITY })).toHaveAttribute("aria-expanded", "false");
        expect(view.getByText("I shortened them to three bullets.")).toBeInTheDocument();
        expect(view.queryByText("Let me look at the style guide.")).not.toBeInTheDocument();
        expect(view.queryByRole("button", { name: /docs\/style\.md/ })).not.toBeInTheDocument();
      });

      it("unfolds the steps of a turn when its activity line is clicked, and folds them on a second click", async () => {
        showing({ turns: [worked()] });
        renderView();
        const activity = await (await conversation()).findByRole("button", { name: ACTIVITY });

        await userEvent.click(activity);

        expect(activity).toHaveAttribute("aria-expanded", "true");
        expect(screen.getByText("Let me look at the style guide.")).toBeInTheDocument();
        expect(screen.getByRole("button", { name: /^Read\s*docs\/style\.md/ })).toBeInTheDocument();

        await userEvent.click(activity);

        expect(activity).toHaveAttribute("aria-expanded", "false");
        expect(screen.queryByText("Let me look at the style guide.")).not.toBeInTheDocument();
      });

      it("unfolds only the turn whose activity line was clicked", async () => {
        showing({ turns: [worked({ activity: "Read 1 file" }), worked({ prompt: "And the changelog.", activity: "Read 3 files" })] });
        renderView();

        await userEvent.click(await (await conversation()).findByRole("button", { name: "Read 3 files" }));

        expect(screen.getAllByText("Let me look at the style guide.")).toHaveLength(1);
        expect(screen.getByRole("button", { name: "Read 1 file" })).toHaveAttribute("aria-expanded", "false");
      });

      it("shows the activity as plain text when the turn has no steps", async () => {
        showing({ turns: [turn({ activity: "Thought for 4 s" })] });

        renderView();

        const view = await conversation();
        expect(view.getByText("Thought for 4 s")).toBeInTheDocument();
        expect(view.queryByRole("button", { name: "Thought for 4 s" })).not.toBeInTheDocument();
      });
    });

    describe("the Detail switch", () => {
      const detail = async () => within(await screen.findByRole("group", { name: "Detail" }));

      it("starts on Story", async () => {
        renderView();

        const levels = await detail();

        expect(levels.getByRole("button", { name: "Story" })).toHaveAttribute("aria-pressed", "true");
        expect(levels.getByRole("button", { name: "Steps" })).toHaveAttribute("aria-pressed", "false");
        expect(levels.getByRole("button", { name: "Full" })).toHaveAttribute("aria-pressed", "false");
      });

      it("shows the steps of every turn in Steps, with tool calls that cannot be unfolded", async () => {
        showing({ turns: [worked({ activity: "Read 1 file" }), worked({ prompt: "And the changelog.", activity: "Read 3 files" })] });
        renderView();

        await userEvent.click((await detail()).getByRole("button", { name: "Steps" }));

        expect(screen.getAllByText("Let me look at the style guide.")).toHaveLength(2);
        const calls = screen.getAllByRole("button", { name: /^Read\s*docs\/style\.md/ });
        expect(calls).toHaveLength(2);
        expect(calls[0]).toBeDisabled();
        expect(screen.queryByText(/Keep headings short\./)).not.toBeInTheDocument();
      });

      it("shows the activity of a turn as plain text once its steps are all shown", async () => {
        showing({ turns: [worked()] });
        renderView();

        await userEvent.click((await detail()).getByRole("button", { name: "Steps" }));

        expect(screen.getByText(ACTIVITY)).toBeInTheDocument();
        expect(screen.queryByRole("button", { name: ACTIVITY })).not.toBeInTheDocument();
      });

      it("lets a tool call show its result in Full", async () => {
        showing({ turns: [worked()] });
        renderView();
        await userEvent.click((await detail()).getByRole("button", { name: "Full" }));
        const call = screen.getByRole("button", { name: /^Read\s*docs\/style\.md/ });
        expect(call).toBeEnabled();
        expect(screen.queryByText(/Keep headings short\./)).not.toBeInTheDocument();

        await userEvent.click(call);

        expect(call).toHaveAttribute("aria-expanded", "true");
        expect(screen.getByText(/Keep headings short\./)).toBeInTheDocument();
      });

      it("hides the result again on a second click", async () => {
        showing({ turns: [worked()] });
        renderView();
        await userEvent.click((await detail()).getByRole("button", { name: "Full" }));
        const call = screen.getByRole("button", { name: /^Read/ });

        await userEvent.click(call);
        await userEvent.click(call);

        expect(call).toHaveAttribute("aria-expanded", "false");
        expect(screen.queryByText(/Keep headings short\./)).not.toBeInTheDocument();
      });

      it("disables a tool call that came back without a result, even in Full", async () => {
        showing({ turns: [worked({ steps: [toolEntry("Bash", "bun run build", "")] })] });
        renderView();

        await userEvent.click((await detail()).getByRole("button", { name: "Full" }));

        expect(screen.getByRole("button", { name: /^Bash/ })).toBeDisabled();
      });
    });

    it("shows what the log left out as a note", async () => {
      showing({ leftOut: "The first 40 messages are left out." });

      renderView();

      expect(await screen.findByText("The first 40 messages are left out.")).toBeInTheDocument();
    });
  });

  describe("exporting", () => {
    it("opens the Export Session dialog when Export… is clicked", async () => {
      renderView();

      await userEvent.click(await screen.findByRole("button", { name: "Export…" }));

      expect(await screen.findByRole("dialog", { name: "Export Session" })).toBeInTheDocument();
    });

    it("disables Export… when the session has no turns", async () => {
      showing({ turns: [] });

      renderView();

      expect(await screen.findByRole("button", { name: "Export…" })).toBeDisabled();
    });
  });

  it("shows no left-out note when the log is complete", async () => {
    renderView();

    await article();

    expect(screen.queryByText(/left out/)).not.toBeInTheDocument();
  });
});
