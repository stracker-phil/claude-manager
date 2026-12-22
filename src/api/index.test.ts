import { describe, expect, it } from "vitest";
import { toAppError } from "./index";

describe("toAppError", () => {
  it.each(["io", "invalid", "not_found", "conflict", "read_only", "internal"])("passes an error of the known kind %s through", (kind) => {
    const error = { kind, message: "Nope" };
    expect(toAppError(error)).toEqual(error);
  });

  it("keeps the field of an invalid error", () => {
    const error = { kind: "invalid", message: "Bad input", field: { path: "name", message: "Required" } };
    expect(toAppError(error)).toEqual(error);
  });

  it.each([
    ["a string", "boom", "boom"],
    ["an Error", new Error("disk full"), "disk full"],
    ["an object with an unknown kind", { kind: "mystery", message: "odd" }, "odd"],
    ["an object with an inherited kind name", { kind: "toString", message: "odd" }, "odd"],
    ["an object without a message", { kind: "io" }, "[object Object]"],
    ["null", null, "null"],
  ])("wraps %s as an io error", (_name, input, message) => {
    expect(toAppError(input)).toEqual({ kind: "io", message });
  });
});
