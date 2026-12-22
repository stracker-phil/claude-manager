import { setUsageRecorder, shownToasts } from "@burrow/ui";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { attempt, fail, logFailure, reportUncaught } from "./feedback";

const mocked = vi.mocked(api, true);
const diskFull = { kind: "io", message: "Disk full", code: null } as const;

beforeEach(() => {
  vi.clearAllMocks();
});

describe("attempt", () => {
  it("resolves to the value of a call that succeeded without a toast", async () => {
    await expect(attempt(Promise.resolve("done"), "Could not save")).resolves.toBe("done");

    expect(shownToasts()).toEqual([]);
  });

  it("resolves to null and shows the failure with its reason as an error toast", async () => {
    mocked.clearHistory.mockRejectedValueOnce(diskFull);

    const result = await attempt(api.clearHistory(), "Could not save");

    expect(result).toBeNull();
    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not save: Disk full" }]);
  });

  it("logs the failure with its kind and without the message", async () => {
    mocked.clearHistory.mockRejectedValueOnce(diskFull);

    await attempt(api.clearHistory(), "Could not save");

    expect(mocked.logError).toHaveBeenCalledWith("Could not save (io)");
  });

  it("still shows the error toast when api.logError rejects", async () => {
    mocked.clearHistory.mockRejectedValueOnce(diskFull);
    mocked.logError.mockRejectedValueOnce(diskFull);

    await expect(attempt(api.clearHistory(), "Could not save")).resolves.toBeNull();

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not save: Disk full" }]);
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
    mocked.clearHistory.mockRejectedValueOnce(diskFull);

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
  it("shows the failure with its reason as an error toast and logs only its kind", () => {
    fail({ kind: "not_found", message: "No such folder", code: null }, "Could not open");

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not open: No such folder" }]);
    expect(mocked.logError).toHaveBeenCalledWith("Could not open (not_found)");
  });
});

describe("reportUncaught", () => {
  it("shows the plain message as an error toast and logs only its kind", () => {
    reportUncaught({ kind: "internal", message: "Lock poisoned", code: null });

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Lock poisoned" }]);
    expect(mocked.logError).toHaveBeenCalledWith("Uncaught error (internal)");
  });
});

describe("logFailure", () => {
  it.each([
    ["an AppError", { kind: "conflict", message: "Changed on disk", code: null }, "conflict"],
    ["any other error", new Error("Changed on disk"), "io"],
  ])("logs the label with the kind of %s and shows no toast", (_, error, kind) => {
    logFailure(error, "Reading the demo folder failed");

    expect(mocked.logError).toHaveBeenCalledWith(`Reading the demo folder failed (${kind})`);
    expect(shownToasts()).toEqual([]);
  });
});
