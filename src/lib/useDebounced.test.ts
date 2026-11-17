import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useDebounced } from "./useDebounced";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("useDebounced", () => {
  it("starts with the value it is given", () => {
    const { result } = renderHook(() => useDebounced("a", 100));

    expect(result.current).toBe("a");
  });

  it("takes a new value only once it has stayed for the delay", () => {
    const { result, rerender } = renderHook(({ value }) => useDebounced(value, 100), { initialProps: { value: "a" } });

    rerender({ value: "b" });
    act(() => void vi.advanceTimersByTime(99));
    expect(result.current).toBe("a");

    act(() => void vi.advanceTimersByTime(1));
    expect(result.current).toBe("b");
  });

  it("waits again from the last change when the value keeps changing", () => {
    const { result, rerender } = renderHook(({ value }) => useDebounced(value, 100), { initialProps: { value: "a" } });

    rerender({ value: "b" });
    act(() => void vi.advanceTimersByTime(60));
    rerender({ value: "c" });
    act(() => void vi.advanceTimersByTime(60));
    expect(result.current).toBe("a");

    act(() => void vi.advanceTimersByTime(40));
    expect(result.current).toBe("c");
  });
});
