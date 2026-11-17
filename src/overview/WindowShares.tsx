import type { WindowShare } from "../api";
import { useGlossary } from "../queries/useNavigation";

/** The every-session total as a share of each context window, as meters. */
export function WindowShares({ windows, warning }: { windows: WindowShare[]; warning: boolean }) {
  const define = useGlossary();
  return (
    <ul className={`window-shares${warning ? " window-shares--warning" : ""}`} aria-label="Context windows">
      {windows.map((window) => (
        <li key={window.window} className="window-share">
          <span className="window-share__label" title={define("context-window")}>{window.label} window</span>
          <span className="window-share__track" aria-hidden>
            <span className="window-share__fill" style={{ width: `${Math.min(window.share, 1) * 100}%` }} />
          </span>
          <span className="window-share__percent">{window.percent}</span>
        </li>
      ))}
    </ul>
  );
}
