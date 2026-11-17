/** An on/off switch; it keeps its size in both states and shows the state by color and the knob's side. Disabled
 *  while reading (`onChange` missing), live while editing. */
export function Switch({ on, label, onChange }: { on: boolean; label: string; onChange?: (on: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      className="switch"
      aria-checked={on}
      aria-label={label}
      disabled={!onChange}
      onClick={() => onChange?.(!on)}
    >
      <span className="switch__knob" aria-hidden />
    </button>
  );
}
