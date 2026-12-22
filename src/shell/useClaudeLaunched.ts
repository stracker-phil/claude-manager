import { toast } from "@burrow/ui";
import { useApiEvent } from "../lib/useApiEvent";

/** Shows how each Launch Claude Code went, however it was run (toolbar, menu, key or palette), as a toast. */
export function useClaudeLaunched() {
  useApiEvent("claude_launched", ({ ok, message }) => toast(ok ? "success" : "error", message));
}
