import { useEnvironment } from "../queries/useEnvironment";

/** The environment's every-session cost in the status bar (ADR 0036); the context-window shares and the model in
 *  its tooltip. Nothing until the first scan is done. */
export function EnvironmentTotal() {
  const { data: environment } = useEnvironment();
  if (!environment) return null;
  const { totals, model } = environment;
  const shares = totals.windows.map((window) => `${window.percent} of a ${window.label} window`).join(", ");
  const details = [
    `Estimated tokens every new session starts with, Claude Code core included: ${shares}`,
    model ? `Model: ${model}` : null,
  ].filter(Boolean);
  return (
    <span className="status-bar__item status-bar__total" title={details.join(". ")}>
      {totals.label} tokens
    </span>
  );
}
