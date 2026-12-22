import type { FieldControlProps } from "@burrow/ui";
import { X } from "lucide-react";
import { useRef, useState, type KeyboardEvent } from "react";

/** A list as tokens: Return (and, for comma-separated fields, a comma) adds what was typed, × or Backspace in the
 *  empty field removes one. */
export function TokenField({ items, onChange, label, commaSeparated, invalid, control }: {
  items: string[];
  onChange: (items: string[]) => void;
  label: string;
  /** Typing a comma adds the entry; entries can't hold one. */
  commaSeparated: boolean;
  invalid?: boolean;
  /** What a `FormField` hands its control. */
  control?: FieldControlProps;
}) {
  const [text, setText] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const add = () => {
    const parts = (commaSeparated ? text.split(",") : [text]).map((part) => part.trim()).filter(Boolean);
    if (parts.length > 0) onChange([...items, ...parts]);
    setText("");
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    // WebKit reports the key press that ends a composition with `isComposing` false and key code 229.
    if (e.nativeEvent.isComposing || e.nativeEvent.keyCode === 229) return;
    if (e.key === "Enter" || (commaSeparated && e.key === ",")) {
      e.preventDefault();
      add();
    } else if (e.key === "Backspace" && text === "" && items.length > 0) {
      onChange(items.slice(0, -1));
    }
  };
  return (
    <div className={`token-field${invalid || control?.["aria-invalid"] ? " edit-control--invalid" : ""}`} onMouseDown={(e) => e.target === e.currentTarget && input.current?.focus()}>
      {items.map((item, index) => (
        <span key={`${index}:${item}`} className="token">
          <span className="token__text">{item}</span>
          <button type="button" className="token__remove" aria-label={`Remove ${item}`} onClick={() => onChange(items.filter((_, at) => at !== index))}>
            <X size={10} aria-hidden />
          </button>
        </span>
      ))}
      <input {...control} ref={input} className="token-field__input" aria-label={label} value={text} spellCheck={false} onChange={(e) => setText(e.target.value)} onKeyDown={onKeyDown} onBlur={add} />
    </div>
  );
}
