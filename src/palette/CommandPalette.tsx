import { Check, Search, Settings, Zap } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { chordLabel, useOverlay } from "@burrow/ui";
import { GlyphIcon } from "../lib/icons";
import { useEnvironment, useRecentProjects } from "../queries/useEnvironment";
import { useMenuCommands } from "../queries/useMenuCommands";
import { useGoToItems } from "../queries/useNavigation";
import { useStore } from "../state/store";
import { collectCommands, type PaletteCommand } from "./commands";
import { itemCommands, OPEN_PROJECT_COMMAND, projectCommands } from "./goTo";
import { parsePrefix, PREFIXES, type Prefix } from "./prefixes";
import { paletteSections } from "./sections";

/** ⌘K over the dimmed window: the menus' commands and the Settings pages; `>` narrows to the commands, `@` goes to
 *  an item (⌘P), `:` switches the project (⌃⌘P). */
export function CommandPalette() {
  const open = useStore((s) => s.paletteOpen);
  const start = useStore((s) => s.paletteText);
  // Opening it again with another prefix starts over.
  return open ? <Palette key={start} start={start} /> : null;
}

function RowIcon({ command }: { command: PaletteCommand }) {
  if (command.glyph) return <GlyphIcon icon={command.glyph} />;
  const Icon = command.settings ? Settings : Zap;
  return <Icon size={16} strokeWidth={1.8} aria-hidden="true" />;
}

function CommandRow({ command, showSection }: { command: PaletteCommand; showSection: boolean }) {
  const meta = command.meta ?? (showSection ? command.section : undefined);
  return (
    <>
      <RowIcon command={command} />
      <span className="palette__summary">
        {command.label}
        {command.note && <span className="palette__note">{command.note}</span>}
      </span>
      {meta && <span className="palette__meta">{meta}</span>}
      {command.binding && <kbd className="palette__shortcut">{chordLabel(command.binding)}</kbd>}
      {command.checked !== undefined && (
        <Check className={command.checked ? "palette__check" : "palette__check palette__check--off"} size={15} aria-hidden="true" />
      )}
    </>
  );
}

/** Every row the palette can show, for each prefix. */
function usePaletteRows() {
  const { data: menu } = useMenuCommands();
  const { data: items } = useGoToItems();
  const { data: projects } = useRecentProjects();
  const { data: environment } = useEnvironment();
  const open = environment?.project?.path ?? null;
  return useMemo(() => {
    const openProjectKey = menu?.find((item) => item.command === OPEN_PROJECT_COMMAND)?.key ?? undefined;
    return {
      commands: collectCommands(menu ?? []),
      items: itemCommands(items ?? []),
      ...projectCommands(projects ?? [], open, openProjectKey),
    };
  }, [menu, items, projects, open]);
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

function Palette({ start }: { start: string }) {
  const setOpen = useStore((s) => s.setPaletteOpen);
  // Holds page keys and menu commands back while open, as Burrow's own overlays do.
  useOverlay("sheet");
  const [text, setText] = useState(start);
  const [active, setActive] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const rows = usePaletteRows();

  const { prefix, query } = parsePrefix(text);
  const sections = paletteSections(prefix?.mode ?? null, query, rows);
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
    // An input method's keys (↵ picks its candidate) belong to it until the text is composed.
    if (e.nativeEvent.isComposing) return;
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

  const placeholder = prefix?.placeholder ?? "Search commands, settings, items and projects";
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
                    aria-current={command.checked || undefined}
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
