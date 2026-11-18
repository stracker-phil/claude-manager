import { beforeEach, describe, expect, it } from "vitest";
import { useSessions } from "./state";

beforeEach(() => useSessions.setState({ session: null }));

describe("useSessions", () => {
  it("starts on the preview", () => {
    expect(useSessions.getState().session).toBeNull();
  });

  it("selects a session by its id and goes back to the preview with null", () => {
    useSessions.getState().select("session-notes-1");
    expect(useSessions.getState().session).toBe("session-notes-1");

    useSessions.getState().select(null);
    expect(useSessions.getState().session).toBeNull();
  });
});
