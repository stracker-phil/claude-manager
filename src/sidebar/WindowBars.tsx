import type { Category, WindowBar } from "../api";
import { CATEGORY_COLOR, isFaded } from "../lib/categories";

/** One bar per context window: how much of it a new session fills, in the donut's colors; the categories outside
 *  the focused one fade. */
export function WindowBars({ bars, focus, explanation }: {
  bars: WindowBar[];
  focus: Category | null;
  explanation: string | undefined;
}) {
  return (
    <div className="window-bars">
      {bars.map((bar) => (
        <div key={bar.label} className="window-bar">
          <div className="window-bar__head">
            <span className="window-bar__label" title={explanation}>{bar.label}</span>
            <span className="window-bar__used">{bar.used}</span>
          </div>
          <div className="window-bar__track" aria-hidden>
            {bar.segments.map((segment) => (
              <span
                key={segment.category}
                className={`window-bar__segment${isFaded(segment.category, focus) ? " window-bar__segment--faded" : ""}`}
                style={{ width: `${segment.share * 100}%`, background: CATEGORY_COLOR[segment.category] }}
              />
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}
