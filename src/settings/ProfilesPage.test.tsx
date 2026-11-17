import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ProfileEntry } from "../api";
import { Toasts } from "../components/Toasts";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { DEMO_PROFILE } from "../test/environment";
import { ProfilesPage } from "./ProfilesPage";

const mocked = vi.mocked(api, true);

const WORK: ProfileEntry = {
  profile: { path: "/Users/demo/.claude-work", name: "Work", displayPath: "~/.claude-work", isDefault: false },
  origin: "sibling",
  note: "Found next to ~/.claude",
  removable: false,
};
const SANDBOX: ProfileEntry = {
  profile: { path: "/Users/demo/sandbox/claude", name: "Sandbox", displayPath: "~/sandbox/claude", isDefault: false },
  origin: "added",
  note: "Added here",
  removable: true,
};
const DEFAULT_ENTRY: ProfileEntry = { profile: DEMO_PROFILE, origin: "default", note: "Claude Code's default", removable: false };

function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <ProfilesPage />
      <Toasts />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.profileEntries.mockResolvedValue([DEFAULT_ENTRY, WORK, SANDBOX]);
});

describe("ProfilesPage", () => {
  it("lists each profile's name with its folder and where it was found", async () => {
    renderPage();

    expect(await screen.findByText("Work")).toBeInTheDocument();
    expect(screen.getByText("~/.claude-work · Found next to ~/.claude")).toBeInTheDocument();
    expect(screen.getByText("~/sandbox/claude · Added here")).toBeInTheDocument();
    expect(screen.getByText("~/.claude · Claude Code's default")).toBeInTheDocument();
  });

  it("offers Remove only on the profiles that can be removed", async () => {
    renderPage();

    await screen.findByText("Sandbox");

    expect(screen.getAllByRole("button", { name: /^Remove / }).map((button) => button.getAttribute("aria-label"))).toEqual(["Remove Sandbox"]);
  });

  it("removes the profile's folder from the list when Remove is clicked", async () => {
    renderPage();

    await userEvent.click(await screen.findByRole("button", { name: "Remove Sandbox" }));

    expect(mocked.removeProfileDir).toHaveBeenCalledWith(SANDBOX.profile.path);
  });

  it("shows an error toast when a profile cannot be removed", async () => {
    mocked.removeProfileDir.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    renderPage();

    await userEvent.click(await screen.findByRole("button", { name: "Remove Sandbox" }));

    await waitFor(() => expect(useStore.getState().toasts).toMatchObject([{ kind: "error", message: "Could not remove the profile: Disk full" }]));
  });

  it("asks Rust to choose a folder when Add Folder… is clicked", async () => {
    renderPage();
    await screen.findByText("Work");

    await userEvent.click(screen.getByRole("button", { name: "Add Folder…" }));

    expect(mocked.chooseProfileDir).toHaveBeenCalled();
  });

  it("shows an error toast when the folder cannot be added", async () => {
    mocked.chooseProfileDir.mockRejectedValue({ kind: "invalid", message: "Not a folder", code: null });
    renderPage();
    await screen.findByText("Work");

    await userEvent.click(screen.getByRole("button", { name: "Add Folder…" }));

    await waitFor(() => expect(useStore.getState().toasts).toMatchObject([{ kind: "error", message: "Could not add the folder: Not a folder" }]));
  });

  it("states that the profiles could not be read when the query fails", async () => {
    mocked.profileEntries.mockRejectedValue({ kind: "io", message: "Settings unreadable", code: null });

    renderPage();

    expect(await screen.findByRole("alert")).toHaveTextContent("Could not read the profiles: Settings unreadable");
    expect(screen.queryByRole("button", { name: "Add Folder…" })).not.toBeInTheDocument();
  });
});
