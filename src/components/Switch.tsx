import { SwitchInput } from "@burrow/ui";

/** An on/off switch named by `label`. Disabled while reading (`onChange` missing), live while editing. */
export function Switch({ on, label, onChange }: { on: boolean; label: string; onChange?: (on: boolean) => void }) {
  return <SwitchInput checked={on} aria-label={label} disabled={!onChange} onChange={(value) => onChange?.(value)} />;
}
