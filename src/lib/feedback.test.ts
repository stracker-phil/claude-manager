import { ConfirmHost, setUsageRecorder, shownToasts } from "@burrow/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { attempt, confirm, fail, toast } from "./feedback";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("toast", () => {
  it("shows the toast with its kind and message", () => {
    toast("info", "Saved");

    expect(shownToasts()).toMatchObject([{ kind: "info", message: "Saved", count: 1 }]);
  });

  it("reports an error toast through api.logError", () => {
    toast("error", "Could not open the demo folder");

    expect(mocked.logError).toHaveBeenCalledWith("Could not open the demo folder");
  });

  it.each(["info", "success"] as const)("does not report a %s toast through api.logError", (kind) => {
    toast(kind, "Saved");

    expect(mocked.logError).not.toHaveBeenCalled();
  });

  it("still shows an error toast when api.logError rejects", async () => {
    mocked.logError.mockRejectedValueOnce({ kind: "io", message: "Disk full", code: null });

    toast("error", "Could not open the demo folder");
    await Promise.resolve();

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not open the demo folder" }]);
  });

  it("keeps the action on the toast", () => {
    toast("success", "Duplicate Release Notes", { label: "Show", run: () => {} });

    expect(shownToasts()).toMatchObject([{ action: { label: "Show" } }]);
  });
});

describe("attempt", () => {
  it("resolves to the value of a call that succeeded without a toast", async () => {
    await expect(attempt(Promise.resolve("done"), "Could not save")).resolves.toBe("done");

    expect(shownToasts()).toEqual([]);
  });

  it("resolves to null and shows the failure with its reason as an error toast", async () => {
    mocked.clearHistory.mockRejectedValueOnce({ kind: "io", message: "Disk full", code: null });

    const result = await attempt(api.clearHistory(), "Could not save");

    expect(result).toBeNull();
    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not save: Disk full" }]);
  });

  it("logs the failure through api.logError", async () => {
    mocked.clearHistory.mockRejectedValueOnce({ kind: "io", message: "Disk full", code: null });

    await attempt(api.clearHistory(), "Could not save");

    expect(mocked.logError).toHaveBeenCalledWith("Could not save: Disk full");
  });
});

describe("a failed request", () => {
  const recorder = vi.fn();

  beforeEach(() => {
    recorder.mockReset();
    setUsageRecorder(recorder);
  });

  afterEach(() => setUsageRecorder(null));

  it("records the kind of its error in the usage log, never the message", async () => {
    mocked.clearHistory.mockRejectedValueOnce({ kind: "io", message: "Disk full", code: null });

    await attempt(api.clearHistory(), "Could not save");

    expect(recorder).toHaveBeenCalledWith({ event: "error", kind: "io" });
    expect(JSON.stringify(recorder.mock.calls)).not.toContain("Disk full");
  });

  it("records nothing when the call succeeds", async () => {
    await attempt(Promise.resolve("done"), "Could not save");

    expect(recorder).not.toHaveBeenCalled();
  });
});

describe("fail", () => {
  it("shows the failure with its reason as an error toast and logs it", () => {
    fail({ kind: "not_found", message: "No such folder", code: null }, "Could not open");

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not open: No such folder" }]);
    expect(mocked.logError).toHaveBeenCalledWith("Could not open: No such folder");
  });
});

describe("confirm", () => {
  const question = { title: "Discard the draft?", text: "It cannot be restored.", action: "Discard" };

  it("shows the question and resolves true when the action is chosen", async () => {
    render(createElement(ConfirmHost));
    const answer = confirm(question);

    expect(await screen.findByRole("alertdialog", { name: question.title })).toHaveAccessibleDescription(question.text);
    await userEvent.click(screen.getByRole("button", { name: "Discard" }));

    await expect(answer).resolves.toBe(true);
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  it("resolves false on Cancel", async () => {
    render(createElement(ConfirmHost));
    const answer = confirm(question);

    await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));

    await expect(answer).resolves.toBe(false);
  });

  it("keeps the sheet open and the question pending when the scrim is pressed", async () => {
    render(createElement(ConfirmHost));
    let settled = false;
    void confirm(question).then(() => {
      settled = true;
    });
    const dialog = await screen.findByRole("alertdialog");

    await userEvent.pointer({ keys: "[MouseLeft>]", target: dialog.parentElement! });

    expect(screen.getByRole("alertdialog", { name: question.title })).toBeInTheDocument();
    expect(settled).toBe(false);
  });
});
