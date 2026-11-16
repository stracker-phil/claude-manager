import { Search, Settings, Zap } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { bindingLabel } from "../commands/registry";
import { ranked } from "../lib/rank";
import { useMenuCommands } from "../queries/useMenuCommands";
import { useStore } from "../state/store";
import { collectCommands, type PaletteCommand } from "./commands";
import { parsePrefix, PREFIXES, type Prefix } from "./prefixes";

interface Section {
  heading: string;
  commands: PaletteCommand[];
}

const searchText = (c: PaletteCommand): [string, string] => [c.label, `${c.section} ${c.detail ?? ""}`];

/** Grouped under their menus while nothing is typed, else one list, best match first (ADR 0031). */
function sectionsFor(commands: PaletteCommand[], query: string): Section[] {
  if (query) {
    const matches = ranked(commands, query, searchText);
    return matches.length > 0 ? [{ heading: "Commands", commands: matches }] : [];
  }
  const sections = new Map<string, PaletteCommand[]>();
  for (const command of commands) sections.set(command.section, [...(sections.get(command.section) ?? []), command]);
  return [...sections].map(([heading, list]) => ({ heading, commands: list }));
}

/** ⌘K over the dimmed window: the menus' commands and the Settings pages; `>` narrows to the commands. */
export function CommandPalette() {
  const open = useStore((s) => s.paletteOpen);
  return open ? <Palette /> : null;
}

function CommandRow({ command, showSection }: { command: PaletteCommand; showSection: boolean }) {
  const Icon = command.settings ? Settings : Zap;
  const meta = showSection ? command.section : undefined;
  return (
    <>
      <Icon size={16} strokeWidth={1.8} aria-hidden="true" />
      <span className="palette__summary">{command.label}</span>
      {meta && <span className="palette__meta">{meta}</span>}
      {command.binding && <kbd className="palette__shortcut">{bindingLabel(command.binding)}</kbd>}
    </>
  );
}

/** One button per prefix; the active one clears it again. */
function PrefixButtons({ active, onPick }: { active: Prefix | null; onPick: (text: string) => void }) {
  return PREFIXES.map((prefix) => {
    const on = active?.char === prefix.char;
    return (
      <button
        key={prefix.char}
        type="button"
        tabIndex={-1}
        className={on ? "palette__prefix palette__prefix--on" : "palette__prefix"}
        aria-pressed={on}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => onPick(on ? "" : prefix.char)}
      >
        <kbd className="palette__prefix-key">{prefix.char}</kbd>
        {prefix.label}
      </button>
    );
  });
}

function Palette() {
  const setOpen = useStore((s) => s.setPaletteOpen);
  const [text, setText] = useState("");
  const [active, setActive] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const { data: menu } = useMenuCommands();
  const commands = useMemo(() => collectCommands(menu ?? []), [menu]);

  const { prefix, query } = parsePrefix(text);
  const shown = prefix?.mode === "commands" ? commands.filter((c) => !c.settings) : commands;
  const sections = sectionsFor(shown, query);
  const all = sections.flatMap((section) => section.commands);
  const indexOf = new Map(all.map((command, i) => [command.id, i]));

  useEffect(() => {
    listRef.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [active]);

  const dismiss = () => setOpen(false);
  const changeText = (next: string) => {
    setText(next);
    setActive(0);
  };
  const narrow = (next: string) => {
    changeText(next);
    inputRef.current?.focus();
  };
  const run = (command: PaletteCommand | undefined) => {
    if (!command) return;
    dismiss();
    command.run();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const handled = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    if (e.key === "Escape") {
      handled();
      dismiss();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      handled();
      if (all.length > 0) setActive((at) => (at + (e.key === "ArrowDown" ? 1 : -1) + all.length) % all.length);
    } else if (e.key === "Enter") {
      handled();
      run(all[active]);
    }
  };

  const placeholder = prefix?.placeholder ?? "Search commands and settings";
  return (
    <div className="palette-scrim" onMouseDown={(e) => e.target === e.currentTarget && dismiss()}>
      <div className="palette" role="dialog" aria-label="Command palette" onKeyDown={onKeyDown}>
        <label className="palette__input">
          <Search size={18} strokeWidth={2} aria-hidden="true" />
          <input
            ref={inputRef}
            autoFocus
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-results"
            aria-label={placeholder}
            placeholder={placeholder}
            value={text}
            onChange={(e) => changeText(e.target.value)}
          />
        </label>
        <div ref={listRef} id="palette-results" className="palette__results scroller" role="listbox" aria-label="Results">
          {sections.map((section, i) => (
            <section key={section.heading} aria-label={section.heading}>
              {i > 0 && <hr className="palette__separator" />}
              <h2 className="palette__caps">{section.heading}</h2>
              {section.commands.map((command) => {
                const at = indexOf.get(command.id) ?? -1;
                return (
                  <div
                    key={command.id}
                    role="option"
                    aria-selected={at === active}
                    className={at === active ? "palette__option palette__option--active" : "palette__option"}
                    onMouseMove={() => setActive(at)}
                    onClick={() => run(command)}
                  >
                    <CommandRow command={command} showSection={query !== ""} />
                  </div>
                );
              })}
            </section>
          ))}
          {all.length === 0 && query !== "" && <p className="palette__empty">No results</p>}
        </div>
        <footer className="palette__footer">
          <PrefixButtons active={prefix} onPick={narrow} />
          <span className="palette__spacer" />
          <span>↩ open</span>
          <span>esc close</span>
        </footer>
      </div>
    </div>
  );
}
