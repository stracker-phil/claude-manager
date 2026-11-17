import { useEffect, useLayoutEffect, useRef } from "react";
import type { EditorView } from "@codemirror/view";
import type { SourceLanguage } from "../api";

type SourceView = typeof import("./sourceView");

interface Props {
  value: string;
  onChange: (value: string) => void;
  /** The accessible name of the text box. */
  label: string;
  /** Rust's choice: Markdown colors and folding, or plain text. */
  language: SourceLanguage;
  invalid?: boolean;
  className?: string;
}

function setAttributes(view: EditorView, label: string, invalid: boolean) {
  const content = view.contentDOM;
  content.setAttribute("aria-label", label);
  content.setAttribute("spellcheck", "false");
  if (invalid) content.setAttribute("aria-invalid", "true");
  else content.removeAttribute("aria-invalid");
}

/**
 * The body as plain source in CodeMirror: Markdown syntax colors, every character visible. Its height follows the
 * text, so the pane scrolls rather than the editor. CodeMirror loads on first use, into a field that already has
 * its minimum height.
 */
export function MarkdownSourceEditor({ value, onChange, label, language, invalid = false, className }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const source = useRef<SourceView | null>(null);
  const latest = useRef({ value, label, invalid, onChange });
  useLayoutEffect(() => {
    latest.current = { value, label, invalid, onChange };
  });

  useEffect(() => {
    let cancelled = false;
    let editor: EditorView | null = null;
    void import("./sourceView").then((loaded) => {
      source.current = loaded;
      if (cancelled || !host.current) return;
      const { value, label, invalid } = latest.current;
      editor = loaded.createSourceView(host.current, value, language, (text) => latest.current.onChange(text));
      setAttributes(editor, label, invalid);
      view.current = editor;
    });
    return () => {
      cancelled = true;
      editor?.destroy();
      view.current = null;
    };
  }, [language]);

  useEffect(() => {
    if (view.current) setAttributes(view.current, label, invalid);
  }, [label, invalid]);

  // A draft replaced from outside (a reload, a reset) replaces the text.
  useEffect(() => {
    if (view.current) source.current?.replaceText(view.current, value);
  }, [value]);

  return <div ref={host} className={`source-editor${invalid ? " edit-control--invalid" : ""}${className ? ` ${className}` : ""}`} />;
}
