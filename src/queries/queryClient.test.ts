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
});
