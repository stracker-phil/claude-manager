import { shownToasts } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { resetStore } from "../state/store";
import { createQueryClient, QUIET } from "./queryClient";

const failing = vi.fn().mockRejectedValue({ kind: "io", message: "The disk is unavailable" });
const toasts = () => shownToasts().map((toast) => [toast.kind, toast.message]);

beforeEach(() => resetStore());

describe("createQueryClient", () => {
  it("shows a failed read as an error toast", async () => {
    const client = createQueryClient();

    await client.fetchQuery({ queryKey: ["demo"], queryFn: failing }).catch(() => {});

    expect(toasts()).toEqual([["error", "The disk is unavailable"]]);
  });

  it("leaves a quiet query's failure to the component that shows it", async () => {
    const client = createQueryClient();

    await client.fetchQuery({ queryKey: ["demo"], queryFn: failing, meta: QUIET }).catch(() => {});

    expect(toasts()).toEqual([]);
  });

  it("shows a failed refetch of a loaded read as an error toast", async () => {
    const client = createQueryClient();
    const read = vi.fn().mockResolvedValueOnce("first").mockRejectedValueOnce({ kind: "io", message: "The disk is unavailable" });
    await client.fetchQuery({ queryKey: ["demo"], queryFn: read });

    await client.fetchQuery({ queryKey: ["demo"], queryFn: read, staleTime: 0 }).catch(() => {});

    expect(toasts()).toEqual([["error", "The disk is unavailable"]]);
  });

  it("keeps a loaded read as it is until Rust says it changed", async () => {
    const client = createQueryClient();
    const read = vi.fn().mockResolvedValueOnce("first").mockResolvedValue("second");
    await client.fetchQuery({ queryKey: ["demo"], queryFn: read });

    const again = await client.fetchQuery({ queryKey: ["demo"], queryFn: read });

    expect(again).toBe("first");
  });
});
