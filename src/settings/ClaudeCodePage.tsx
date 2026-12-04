import { Group, NumberField, Row, SegmentedControl } from "@burrow/ui";
import { api, toAppError, type ContextWindowChoice, type TerminalApp, type TerminalInfo } from "../api";
import { useTerminals } from "../queries/useLaunch";
import { useSettings } from "../queries/useSettings";
import type { SettingsRow } from "../registry/settingsPages";
import { attempt } from "../lib/feedback";

export const CLAUDE_CODE_ROWS: SettingsRow[] = [
  { id: "terminal", title: "Terminal", keywords: ["launch", "iterm", "ghostty", "warp", "shell"] },
  { id: "core-tokens", title: "Claude Code core", keywords: ["system prompt", "tools", "tokens", "estimate", "cost"] },
  { id: "warn-above", title: "Warn above", keywords: ["warning", "threshold", "budget", "amber", "tokens"] },
  { id: "context-window", title: "Context window", keywords: ["200k", "1M", "bars", "budget", "model", "default"] },
];

/** One segment per terminal app; one that isn't installed is off, unless it is the chosen one. */
function TerminalPicker({ terminals, value }: { terminals: TerminalInfo[]; value: TerminalApp }) {
  const choose = (app: TerminalApp) => void attempt(api.setTerminal(app), "Could not change the terminal");
  const missing = terminals.filter((terminal) => !terminal.installed);
  return (
    <SegmentedControl
      label="Terminal"
      options={terminals.map((terminal) => terminal.app)}
      labels={Object.fromEntries(terminals.map((terminal) => [terminal.app, terminal.name]))}
      titles={Object.fromEntries(missing.map((terminal) => [terminal.app, `${terminal.name} isn't installed`]))}
      disabledOptions={missing.map((terminal) => terminal.app).filter((app) => app !== value)}
      value={value}
      onChange={choose}
    />
  );
}

/** Rust's refusal of a token count: its message for the field, else the error's. */
async function saveTokens(save: (tokens: number) => Promise<void>, tokens: number): Promise<string | null> {
  try {
    await save(tokens);
    return null;
  } catch (e) {
    const error = toAppError(e);
    return error.field?.message ?? error.message;
  }
}

/** A whole number of tokens; the limits are Rust's, so its refusal shows below the field. `min` only keeps out
 *  negatives, which the `u32` behind the command can't carry. */
function TokensRow({ label, anchor, description, value, save }: {
  label: string;
  anchor: string;
  description: string;
  value: number;
  save: (tokens: number) => Promise<void>;
}) {
  return (
    <NumberField
      label={label}
      anchor={anchor}
      description={description}
      value={value}
      min={0}
      suffix="tokens"
      texts={{ whole: "Enter a whole number of tokens" }}
      onCommit={(tokens) => saveTokens(save, tokens)}
    />
  );
}

function WindowPicker({ choices }: { choices: ContextWindowChoice[] }) {
  const select = (size: number) => void attempt(api.setContextWindow(size), "Could not change the context window");
  const selected = choices.find((choice) => choice.selected);
  return (
    <SegmentedControl
      label="Context window"
      options={choices.map((choice) => String(choice.window))}
      labels={Object.fromEntries(choices.map((choice) => [String(choice.window), choice.label]))}
      value={selected ? String(selected.window) : null}
      onChange={(window) => select(Number(window))}
    />
  );
}

/** Settings → Claude Code: the terminal, and what measures a session when the session logs don't say. */
export function ClaudeCodePage() {
  const { data: settings } = useSettings();
  const { data: terminals } = useTerminals();
  if (!settings) return null;
  return (
    <Group>
      <Row
        label="Terminal"
        anchor="terminal"
        description="Launch Claude Code opens it in the project, on the open profile. Apps that aren't installed are off."
      >
        <TerminalPicker terminals={terminals ?? []} value={settings.terminal} />
      </Row>
      <TokensRow
        label="Claude Code core"
        anchor="core-tokens"
        description="Claude Code's system prompt and built-in tools, counted in every session's estimate. Used until a session of the project has been measured."
        value={settings.coreTokens}
        save={api.setCoreTokens}
      />
      <TokensRow
        label="Warn above"
        anchor="warn-above"
        description="The every-session total turns amber in the status bar and the overview above this many tokens."
        value={settings.warnAbove}
        save={api.setWarnAbove}
      />
      <Row
        label="Context window"
        anchor="context-window"
        description="Used when no recent session shows which window the model gets. A [1m] model, or a session that held more than 200k tokens, means 1M."
      >
        <WindowPicker choices={settings.contextWindows ?? []} />
      </Row>
    </Group>
  );
}
