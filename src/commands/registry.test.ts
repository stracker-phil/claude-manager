import { registerPageCommands, runVia, setUsageRecorder, useOverlay, type PageCommand } from "@burrow/ui";
import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  commandOf,
  hasCommandOrControl,
  registerFamilies,
  registerRecorded,
  resolveBinding,
  runMenuCommand,
  storedBinding,
} from "./registry";

const command = (patch: Partial<PageCommand> = {}): PageCommand => ({ id: "demo.run", title: "Run demo", run: vi.fn(), ...patch });
const family = (run = vi.fn()) => ({ prefix: "go.source.", title: "Source", run });

describe("command families", () => {
  it("finds a family's command with the rest of the id as its argument", () => {
    const run = vi.fn();
    registerFamilies([family(run)]);

    const found = commandOf("go.source.plugin:review-kit");
    void found?.run();

    expect(found?.title).toBe("Source");
    expect(run).toHaveBeenCalledWith("plugin:review-kit");
  });

  it("lets a registered command win over a family", () => {
    const run = vi.fn();
    const exact = command({ id: "go.source.user" });
    registerFamilies([family(run)]);
    registerPageCommands([exact]);

    expect(commandOf("go.source.user")).toBe(exact);
  });

  it("does not match the bare prefix or another id", () => {
    registerFamilies([family()]);

    expect(commandOf("go.source.")).toBeUndefined();
    expect(commandOf("go.location.user")).toBeUndefined();
  });

  it("forgets the families once the returned function is called", () => {
    const unregister = registerFamilies([family()]);

    unregister();

    expect(commandOf("go.source.user")).toBeUndefined();
  });
});

describe("runMenuCommand", () => {
  it("runs a registered command and reports true", () => {
    const run = vi.fn();
    registerPageCommands([command({ run })]);

    expect(runMenuCommand("demo.run")).toBe(true);
    expect(run).toHaveBeenCalled();
  });

  it("reports false for an unknown id", () => {
    expect(runMenuCommand("nope")).toBe(false);
  });

  it("does not run a command whose when() is false", () => {
    const run = vi.fn();
    registerPageCommands([command({ run, when: () => false })]);

    expect(runMenuCommand("demo.run")).toBe(false);
    expect(run).not.toHaveBeenCalled();
  });

  it("runs a family command with its argument", () => {
    const run = vi.fn();
    registerFamilies([family(run)]);

    expect(runMenuCommand("go.source.user")).toBe(true);
    expect(run).toHaveBeenCalledWith("user");
  });

  it("does not run the bare family prefix", () => {
    registerFamilies([family()]);

    expect(runMenuCommand("go.source.")).toBe(false);
  });

  describe("while a sheet is open", () => {
    it("holds back a registered command and a family command", () => {
      const run = vi.fn();
      const familyRun = vi.fn();
      registerPageCommands([command({ run })]);
      registerFamilies([family(familyRun)]);
      renderHook(() => useOverlay("sheet"));

      expect(runMenuCommand("demo.run")).toBe(false);
      expect(runMenuCommand("go.source.user")).toBe(false);
      expect(run).not.toHaveBeenCalled();
      expect(familyRun).not.toHaveBeenCalled();
    });

    it("runs them when the request comes from the overlay itself", () => {
      const run = vi.fn();
      const familyRun = vi.fn();
      registerPageCommands([command({ run })]);
      registerFamilies([family(familyRun)]);
      renderHook(() => useOverlay("sheet"));

      expect(runMenuCommand("demo.run", { fromOverlay: true })).toBe(true);
      expect(runMenuCommand("go.source.user", { fromOverlay: true })).toBe(true);
      expect(run).toHaveBeenCalled();
      expect(familyRun).toHaveBeenCalledWith("user");
    });

    it("still runs a command marked aboveOverlays", () => {
      const run = vi.fn();
      registerPageCommands([command({ run, aboveOverlays: true })]);
      renderHook(() => useOverlay("sheet"));

      expect(runMenuCommand("demo.run")).toBe(true);
      expect(run).toHaveBeenCalled();
    });
  });
});

describe("the usage log", () => {
  const recorder = vi.fn();

  beforeEach(() => {
    recorder.mockReset();
    setUsageRecorder(recorder);
  });

  afterEach(() => setUsageRecorder(null));

  it("records a recorded command run by its key", () => {
    const run = vi.fn();
    registerRecorded([command({ id: "demo.recorded", run })]);

    runMenuCommand("demo.recorded");

    expect(run).toHaveBeenCalled();
    expect(recorder).toHaveBeenCalledWith({ event: "command", id: "demo.recorded", via: "key" });
  });

  it("records where a recorded command came from", () => {
    registerRecorded([command({ id: "demo.recorded" })]);

    runVia("button", () => runMenuCommand("demo.recorded"));

    expect(recorder).toHaveBeenCalledWith({ event: "command", id: "demo.recorded", via: "button" });
  });

  it("records nothing for a command the menu already recorded in Rust", () => {
    registerRecorded([command({ id: "demo.recorded" })]);

    runVia(null, () => runMenuCommand("demo.recorded"));

    expect(recorder).not.toHaveBeenCalled();
  });

  it("records a family command by its family alone, never its argument", () => {
    registerFamilies([{ prefix: "go.location.", title: "Location", run: vi.fn() }]);

    runMenuCommand("go.location.~/projects/acme");

    expect(recorder).toHaveBeenCalledWith({ event: "command", id: "go.location", via: "key" });
    expect(JSON.stringify(recorder.mock.calls)).not.toContain("acme");
  });
});

describe("storedBinding", () => {
  it.each([
    ["shift+mod+k", "Mod+Shift+K"],
    ["Mod+Shift+K", "Mod+Shift+K"],
    ["cmd+k", "Mod+K"],
    ["alt+ctrl+cmd+j", "Mod+Ctrl+Alt+J"],
  ])("spells %j as %j", (input, expected) => {
    expect(storedBinding(input)).toBe(expected);
  });

  it.each([[""], ["Mod"], ["Mod+K+L"], [null], [undefined]])("is null for %j", (input) => {
    expect(storedBinding(input)).toBeNull();
  });
});

describe("resolveBinding", () => {
  it("uses the default when the owner set nothing", () => {
    expect(resolveBinding("a", "mod+o", {})).toBe("Mod+O");
  });

  it("prefers the owner's key and spells it the stored way", () => {
    expect(resolveBinding("a", "Mod+O", { a: "shift+mod+p" })).toBe("Mod+Shift+P");
  });

  it("is null when the owner removed the key", () => {
    expect(resolveBinding("a", "Mod+O", { a: null })).toBeNull();
  });

  it("is null without an owner's key or a default", () => {
    expect(resolveBinding("a", undefined, {})).toBeNull();
  });

  it("is null for an owner's key that cannot be parsed", () => {
    expect(resolveBinding("a", "Mod+O", { a: "Mod" })).toBeNull();
  });
});

describe("hasCommandOrControl", () => {
  it.each(["Mod+K", "Ctrl+K", "Mod+Shift+K", "Ctrl+Alt+Space", "Mod++"])("accepts %j", (binding) => {
    expect(hasCommandOrControl(binding)).toBe(true);
  });

  it.each(["K", "Shift+K", "Alt+K", "Alt+Shift+ArrowUp", "Escape", "+"])("rejects %j", (binding) => {
    expect(hasCommandOrControl(binding)).toBe(false);
  });
});
