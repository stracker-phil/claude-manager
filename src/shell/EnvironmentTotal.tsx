import { useEnvironment } from "../queries/useEnvironment";
import { useGlossary } from "../queries/useNavigation";
import { usePreviewSwitches, useSessionPreview } from "../queries/useOverview";

/** The every-session cost with its share of the context window in the status bar (ADR 0038), or its change while
 *  the preview leaves sources out or turns plugins on. */
export function EnvironmentTotal() {
  const { data: environment } = useEnvironment();
  const { data: switches } = usePreviewSwitches();
  const switched = !!switches && switches.off.length + switches.on.length > 0;
  const { data: preview } = useSessionPreview(switched);
  const define = useGlossary();
  if (!environment) return null;
  const { totals, model } = environment;
  const previewing = switched && preview?.change ? preview : null;
  const shown = previewing
    ? {
        label: `${previewing.change} tokens every session (${previewing.delta}) in preview`,
        windows: previewing.windows,
        warning: previewing.warning,
        title: "Estimated tokens a new session would start with as the session preview switches sources",
      }
    : {
        label: `${totals.label} tokens every session · ${totals.context}`,
        windows: totals.windows,
        warning: totals.warning,
        title: "Estimated tokens every new session starts with, Claude Code core included",
      };
  const shares = shown.windows.map((window) => `${window.percent} of a ${window.label} window`).join(", ");
  const details = [`${shown.title}: ${shares}`, model ? `Model: ${model}` : null].filter(Boolean);
  const estimate = define("estimate");
  return (
    <span
      className={shown.warning ? "status-bar__item status-bar__total status-bar__total--warning" : "status-bar__item status-bar__total"}
      title={estimate ? `${details.join(". ")}\n${estimate}` : details.join(". ")}
    >
      {shown.label}
    </span>
  );
}
