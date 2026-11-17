import { useId, useLayoutEffect, useRef, type TextareaHTMLAttributes } from "react";
import type { DraftValue, FieldError, FieldSpec } from "../api";
import { TokenField } from "./TokenField";

/** A text area that grows with its text, so the pane scrolls rather than the field. */
export function AutoTextarea({ value, className, ...rest }: TextareaHTMLAttributes<HTMLTextAreaElement> & { value: string }) {
  const area = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const el = area.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  }, [value]);
  return <textarea ref={area} rows={1} className={className} value={value} {...rest} />;
}

/** Rust's error for a field, under it. */
export function FieldMessage({ error }: { error: FieldError | undefined }) {
  if (!error) return null;
  return (
    <p className="edit-error" role="alert">
      {error.message}
    </p>
  );
}

interface Choice {
  value: string;
  label: string;
}

function flagChoices(spec: FieldSpec): Choice[] {
  const unset = spec.default === true ? "Default (On)" : spec.default === false ? "Default (Off)" : "Not set";
  return [
    { value: "", label: unset },
    { value: "true", label: "On" },
    { value: "false", label: "Off" },
  ];
}

/** The options, with a value the file has that isn't one of them first. */
function enumChoices(spec: FieldSpec, text: string): Choice[] {
  const options = text && !spec.options.includes(text) ? [text, ...spec.options] : spec.options;
  return [{ value: "", label: "Not set" }, ...options.map((option) => ({ value: option, label: option }))];
}

interface ControlProps {
  spec: FieldSpec;
  invalid: boolean;
}

const controlClass = (invalid: boolean) => `edit-control${invalid ? " edit-control--invalid" : ""}`;

function SelectField({ spec, invalid, value, choices, onChange }: ControlProps & {
  value: string;
  choices: Choice[];
  onChange: (value: string) => void;
}) {
  return (
    <select className={controlClass(invalid)} aria-label={spec.label} aria-invalid={invalid || undefined} value={value} onChange={(e) => onChange(e.target.value)}>
      {choices.map((choice) => (
        <option key={choice.value} value={choice.value}>
          {choice.label}
        </option>
      ))}
    </select>
  );
}

function TextField({ spec, invalid, value, onChange }: ControlProps & { value: string; onChange: (value: string) => void }) {
  return <AutoTextarea className={controlClass(invalid)} aria-label={spec.label} aria-invalid={invalid || undefined} value={value} onChange={(e) => onChange(e.target.value)} />;
}

/** One line, suggesting the spec's options while allowing any value. */
function OptionsInput({ spec, invalid, value, onChange }: ControlProps & { value: string; onChange: (value: string) => void }) {
  const optionsId = useId();
  const suggests = spec.options.length > 0;
  return (
    <>
      <input
        className={controlClass(invalid)}
        aria-label={spec.label}
        aria-invalid={invalid || undefined}
        value={value}
        spellCheck={false}
        list={suggests ? optionsId : undefined}
        onChange={(e) => onChange(e.target.value)}
      />
      {suggests && (
        <datalist id={optionsId}>
          {spec.options.map((option) => (
            <option key={option} value={option} />
          ))}
        </datalist>
      )}
    </>
  );
}

/** The control for a field of `spec`: text, a menu of options, on/off/default, or tokens. */
export function FieldControl({ spec, value, error, onChange }: {
  spec: FieldSpec;
  value: DraftValue;
  error: FieldError | undefined;
  onChange: (value: DraftValue) => void;
}) {
  const invalid = !!error;
  const setText = (text: string) => onChange({ kind: "text", text });
  switch (value.kind) {
    case "flag":
      return (
        <SelectField
          spec={spec}
          invalid={invalid}
          value={value.on === null ? "" : String(value.on)}
          choices={flagChoices(spec)}
          onChange={(on) => onChange({ kind: "flag", on: on === "" ? null : on === "true" })}
        />
      );
    case "list":
      return <TokenField items={value.items} label={spec.label} commaSeparated={spec.kind === "csv"} invalid={invalid} onChange={(items) => onChange({ kind: "list", items })} />;
    case "text":
      if (spec.kind === "enum" && !spec.allowCustom) {
        return <SelectField spec={spec} invalid={invalid} value={value.text} choices={enumChoices(spec, value.text)} onChange={setText} />;
      }
      if (spec.kind === "text") return <TextField spec={spec} invalid={invalid} value={value.text} onChange={setText} />;
      return <OptionsInput spec={spec} invalid={invalid} value={value.text} onChange={setText} />;
  }
}
