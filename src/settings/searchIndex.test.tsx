import { render, waitFor } from "@testing-library/react";
import { settingsIndexProblems } from "@burrow/ui";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { settingsPages } from "../registry/settingsPages";
import { resetStore } from "../state/store";
import { SettingsApp } from "../windows/settings/SettingsApp";
import { registerCoreSettingsPages } from "./pages";

const mocked = vi.mocked(api, true);

const PAGE_IDS = ["claude-code", "profiles", "appearance", "shortcuts", "status", "privacy", "about"];

const pageRows = (id: string) => settingsPages().find((page) => page.id === id)?.rows ?? [];

async function renderPageLoaded(id: string) {
  window.history.replaceState({}, "", `/?page=${id}`);
  const { container } = render(<SettingsApp client={createQueryClient()} />);
  await waitFor(() => expect(container.querySelector(".settings-row"), `page "${id}" shows no rows`).not.toBeNull());
  return container;
}

beforeAll(async () => {
  mocked.menuShortcuts.mockResolvedValue([
    { menu: "File", label: "Quit", command: "app:quit", defaultKey: "Mod+Q", key: "Mod+Q" },
    { menu: "Edit", label: "Find…", command: "app:find", defaultKey: "Mod+F", key: null },
  ]);
  registerCoreSettingsPages();
  await vi.waitFor(() => expect(pageRows("shortcuts").map((row) => row.id)).toContain("shortcut:app:quit"));
});

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

afterEach(() => {
  window.history.replaceState({}, "", "/");
});

describe("the Settings search index", () => {
  it("covers every registered page", () => {
    expect(settingsPages().map((page) => page.id).sort()).toEqual([...PAGE_IDS].sort());
  });

  it.each(PAGE_IDS)("agrees with what the %s page shows", async (id) => {
    const page = await renderPageLoaded(id);

    expect(settingsIndexProblems(page, pageRows(id))).toEqual([]);
  });
});
