import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetStore, useStore } from "../state/store";
import { Toasts } from "./Toasts";

const mocked = vi.mocked(api, true);

const show = (...args: Parameters<ReturnType<typeof useStore.getState>["toast"]>) => act(() => useStore.getState().toast(...args));
const advance = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("Toasts", () => {
  it("renders nothing while there are no toasts", () => {
    render(<Toasts />);

    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows success and info toasts as status messages", () => {
    render(<Toasts />);

    show("success", "Saved the settings");
    show("info", "Scan is paused");

    const statuses = screen.getAllByRole("status");
    expect(statuses).toHaveLength(2);
    expect(statuses[0]).toHaveTextContent("Saved the settings");
    expect(statuses[1]).toHaveTextContent("Scan is paused");
  });

  it("shows an error toast as an alert with a generic title", () => {
    render(<Toasts />);

    show("error", "Could not open example.com");

    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("Something went wrong");
    expect(alert).toHaveTextContent("Could not open example.com");
  });

  it("reports the message of an error toast to the log through the api", () => {
    render(<Toasts />);

    show("error", "Disk full");

    expect(mocked.logError).toHaveBeenCalledWith("Disk full");
  });

  it("still shows an error toast when logging it fails", () => {
    mocked.logError.mockRejectedValue({ kind: "io", message: "No log", code: null });
    render(<Toasts />);

    show("error", "Disk full");

    expect(screen.getByRole("alert")).toHaveTextContent("Disk full");
  });

  it("does not log info toasts", () => {
    render(<Toasts />);

    show("info", "Scan is paused");

    expect(mocked.logError).not.toHaveBeenCalled();
  });

  describe("repeated toasts", () => {
    it("folds an identical info toast into one with a count", () => {
      render(<Toasts />);

      show("info", "Scan is paused");
      show("info", "Scan is paused");
      show("info", "Scan is paused");

      expect(screen.getAllByRole("status")).toHaveLength(1);
      expect(screen.getByRole("status")).toHaveTextContent("×3");
    });

    it("shows the count in the title of a repeated error", () => {
      render(<Toasts />);

      show("error", "Disk full");
      show("error", "Disk full");

      expect(screen.getByRole("alert")).toHaveTextContent("Something went wrong (×2)");
    });
  });

  describe("error details", () => {
    it("strips the 'Unexpected error:' prefix and has no Details button for a single line", () => {
      render(<Toasts />);

      show("error", "Unexpected error: Item not found");

      const alert = screen.getByRole("alert");
      expect(alert).toHaveTextContent("Item not found");
      expect(alert).not.toHaveTextContent("Unexpected error");
      expect(within(alert).queryByRole("button", { name: "Details" })).not.toBeInTheDocument();
    });

    it("hides the lines after the first behind Details, which toggles them", () => {
      render(<Toasts />);
      show("error", "Launch failed\nexit code 127\ntrace id 42");

      const alert = screen.getByRole("alert");
      expect(alert).toHaveTextContent("Launch failed");
      expect(alert).not.toHaveTextContent("exit code 127");

      fireEvent.click(within(alert).getByRole("button", { name: "Details" }));
      expect(alert).toHaveTextContent("exit code 127");
      expect(alert).toHaveTextContent("trace id 42");

      fireEvent.click(within(alert).getByRole("button", { name: "Hide details" }));
      expect(alert).not.toHaveTextContent("exit code 127");
    });

    it("cuts a long first line to a headline and moves the full text into the details", () => {
      render(<Toasts />);
      const long = `${"a".repeat(200)}END`;
      show("error", long);

      const alert = screen.getByRole("alert");
      expect(alert).toHaveTextContent(`${"a".repeat(157)}…`);
      expect(alert).not.toHaveTextContent("END");

      fireEvent.click(within(alert).getByRole("button", { name: "Details" }));
      expect(alert).toHaveTextContent(long);
    });
  });

  describe("dismissal", () => {
    it("removes a toast when its Dismiss button is clicked, leaving the others", () => {
      render(<Toasts />);
      show("info", "First note");
      show("info", "Second note");

      fireEvent.click(within(screen.getByText("First note").closest("[role=status]") as HTMLElement).getByRole("button", { name: "Dismiss" }));

      expect(screen.queryByText("First note")).not.toBeInTheDocument();
      expect(screen.getByText("Second note")).toBeInTheDocument();
    });

    it.each([
      ["success", 2500],
      ["info", 4000],
      ["error", 8000],
    ] as const)("dismisses a %s toast by itself after %i ms", async (kind, ms) => {
      render(<Toasts />);
      show(kind, "Something to read");

      await advance(ms - 1);
      expect(screen.getByText("Something to read")).toBeInTheDocument();

      await advance(1);
      expect(screen.queryByText("Something to read")).not.toBeInTheDocument();
    });
  });

  describe("while the page is hidden", () => {
    let state: DocumentVisibilityState;
    const setVisibility = (next: DocumentVisibilityState) => {
      state = next;
      act(() => {
        document.dispatchEvent(new Event("visibilitychange"));
      });
    };

    beforeEach(() => {
      state = "visible";
      Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
    });

    afterEach(() => {
      Reflect.deleteProperty(document, "visibilityState");
    });

    it("keeps an error toast shown while hidden and dismisses it 8 seconds after the page becomes visible", async () => {
      state = "hidden";
      render(<Toasts />);
      show("error", "Could not open example.com");

      await advance(20_000);
      expect(screen.getByRole("alert")).toBeInTheDocument();

      setVisibility("visible");
      await advance(7999);
      expect(screen.getByRole("alert")).toBeInTheDocument();

      await advance(1);
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("pauses the countdown while hidden and resumes with the remaining time", async () => {
      render(<Toasts />);
      show("error", "Could not open example.com");
      await advance(5000);

      setVisibility("hidden");
      await advance(60_000);
      expect(screen.getByRole("alert")).toBeInTheDocument();

      setVisibility("visible");
      await advance(2500);
      expect(screen.getByRole("alert")).toBeInTheDocument();

      await advance(1000);
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("starts the full time again when a repeated toast replaces it after a pause", async () => {
      render(<Toasts />);
      show("error", "Disk full");
      await advance(5000);
      setVisibility("hidden");
      await advance(10_000);
      setVisibility("visible");

      show("error", "Disk full");
      await advance(7999);
      expect(screen.getByRole("alert")).toHaveTextContent("×2");

      await advance(1);
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });
  });

  describe("with an action", () => {
    it("shows the action button, runs it on click and dismisses the toast", () => {
      const run = vi.fn();
      render(<Toasts />);
      show("success", "Archived the item", { label: "Restore", run });

      fireEvent.click(screen.getByRole("button", { name: "Restore" }));

      expect(run).toHaveBeenCalled();
      expect(screen.queryByText("Archived the item")).not.toBeInTheDocument();
    });

    it("stays for 10 seconds instead of the kind's usual time", async () => {
      render(<Toasts />);
      show("success", "Archived the item", { label: "Restore", run: vi.fn() });

      await advance(9999);
      expect(screen.getByText("Archived the item")).toBeInTheDocument();

      await advance(1);
      expect(screen.queryByText("Archived the item")).not.toBeInTheDocument();
    });

    it("stays for the action's own time when it sets one", async () => {
      render(<Toasts />);
      show("success", "Archived the item", { label: "Restore", run: vi.fn(), ttlMs: 30_000 });

      await advance(29_999);
      expect(screen.getByText("Archived the item")).toBeInTheDocument();

      await advance(1);
      expect(screen.queryByText("Archived the item")).not.toBeInTheDocument();
    });
  });
});
