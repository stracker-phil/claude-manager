import { SegmentedControl } from "@burrow/ui";
import { useEffect, useState, type FormEvent } from "react";
import { api, toAppError, type ContextWindowChoice, type TerminalApp, type TerminalInfo } from "../api";
import { useTerminals } from "../queries/useLaunch";
import { useSettings } from "../queries/useSettings";
import type { SettingsRow } from "../registry/settingsPages";
import { attempt } from "../state/attempt";
import { Group, Row } from "./controls";

export const CLAUDE_CODE_ROWS: SettingsRow[] = [
  { id: "terminal", title: "Terminal", keywords: ["launch", "iterm", "ghostty", "warp", "shell"] },
  { id: "core-tokens", title: "Claude Code core", keywords: ["system prompt", "tools", "tokens", "estimate", "cost"] },
  { id: "warn-above", title: "Warn above", keywords: ["warning", "threshold", "budget", "amber", "tokens"] },
  { id: "context-window", title: "Context window", keywords: ["200k", "1M", "bars", "budget", "model", "default"] },
];

/** One segment per terminal app; one that isn't installed is off, unless it is the chosen one. */
function TerminalPicker({ terminals, value }: { terminals: TerminalInfo[]; value: TerminalApp | undefined }) {
  const choose = (app: TerminalApp) => void attempt(api.setTerminal(app), "Could not change the terminal");
  return (
    <div className="segmented" role="group" aria-label="Terminal">
      {terminals.map(({ app, name, installed }) => (
        <button
          key={app}
          type="button"
          className="segmented__btn"
          aria-pressed={value === app}
          disabled={!installed && value !== app}
          title={installed ? undefined : `${name} isn't installed`}
          onClick={() => choose(app)}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

/** A whole number of tokens, saved on Enter or when the field loses the focus; Rust's limit shows below it. */
function TokensField({ value, label, onSave }: { value: number | undefined; label: string; onSave: (tokens: number) => Promise<void> }) {
  const [text, setText] = useState(value === undefined ? "" : String(value));
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (value !== undefined) setText(String(value));
  }, [value]);
  const save = () => {
    const trimmed = text.trim();
    if (!/^\d+$/.test(trimmed)) {
      setError("Enter a whole number of tokens");
      return;
    }
    const tokens = Number(trimmed);
    if (tokens === value) {
      setError(null);
      return;
    }
    onSave(tokens).then(
      () => setError(null),
      (e: unknown) => {
        const error = toAppError(e);
        setError(error.field?.message ?? error.message);
      },
    );
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save();
  };
  return (
    <form className="settings-number" onSubmit={submit}>
      <input
        className={`edit-control${error ? " edit-control--invalid" : ""}`}
        aria-label={label}
        aria-invalid={error ? true : undefined}
        inputMode="numeric"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={save}
      />
      <span className="settings-number-unit">tokens</span>
      {error && <p className="edit-error">{error}</p>}
    </form>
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
  return (
    <Group>
      <Row
        label="Terminal"
        anchor="terminal"
        description="Launch Claude Code opens it in the project, on the open profile. Apps that aren't installed are off."
      >
        <TerminalPicker terminals={terminals ?? []} value={settings?.terminal} />
      </Row>
      <Row
        label="Claude Code core"
        anchor="core-tokens"
        description="Claude Code's system prompt and built-in tools, counted in every session's estimate. Used until a session of the project has been measured."
      >
        <TokensField value={settings?.coreTokens} label="Claude Code core" onSave={api.setCoreTokens} />
      </Row>
      <Row
        label="Warn above"
        anchor="warn-above"
        description="The every-session total turns amber in the status bar and the overview above this many tokens."
      >
        <TokensField value={settings?.warnAbove} label="Warn above" onSave={api.setWarnAbove} />
      </Row>
      <Row
        label="Context window"
        anchor="context-window"
        description="Used when no recent session shows which window the model gets. A [1m] model, or a session that held more than 200k tokens, means 1M."
      >
        <WindowPicker choices={settings?.contextWindows ?? []} />
      </Row>
    </Group>
  );
}
