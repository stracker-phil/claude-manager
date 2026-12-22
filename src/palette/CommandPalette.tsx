import { Settings, Zap } from "lucide-react";
import { useMemo, useState } from "react";
import { chordLabel, Palette, parsePrefix, recordCommand, runVia, type PaletteRow, type PaletteSection } from "@burrow/ui";
import { GlyphIcon } from "../lib/icons";
import { useEnvironment, useRecentProjects } from "../queries/useEnvironment";
import { useMenuCommands } from "../queries/useMenuCommands";
import { useGoToItems } from "../queries/useNavigation";
import { useStore } from "../state/store";
import { usageIdOf } from "../usage/usageId";
import { collectCommands, type PaletteCommand } from "./commands";
import { itemCommands, OPEN_PROJECT_COMMAND, projectCommands } from "./goTo";
import { PREFIXES, type Prefix } from "./prefixes";
import { paletteSections } from "./sections";

/** ⌘K over the dimmed window: the menus' commands and the Settings pages; `>` narrows to the commands, `@` goes to
 *  an item (⌘P), `:` switches the project (⌃⌘P). */
export function CommandPalette() {
  const open = useStore((s) => s.paletteOpen);
  const start = useStore((s) => s.paletteText);
  // Opening it again with another prefix starts over.
  return open ? <CommandPaletteBody key={start} start={start} /> : null;
}

function rowIcon(command: PaletteCommand) {
  if (command.glyph) return <GlyphIcon icon={command.glyph} />;
  const Icon = command.settings ? Settings : Zap;
  return <Icon size={16} strokeWidth={1.8} aria-hidden="true" />;
}

function rowOf(command: PaletteCommand, showSection: boolean): PaletteRow {
  return {
    id: command.id,
    title: command.label,
    note: command.note,
    meta: command.meta ?? (showSection ? command.section : undefined),
    icon: rowIcon(command),
    keys: command.binding ? chordLabel(command.binding) : undefined,
    checked: command.checked,
  };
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
        className="palette__prefix"
        aria-pressed={on}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => onPick(on ? "" : prefix.char)}
      >
        <kbd className="keycap">{prefix.char}</kbd>
        {prefix.label}
      </button>
    );
  });
}

function CommandPaletteBody({ start }: { start: string }) {
  const setOpen = useStore((s) => s.setPaletteOpen);
  const [text, setText] = useState(start);
  const rows = usePaletteRows();
  const { prefix, query } = parsePrefix(text, PREFIXES);
  const found = paletteSections(prefix?.mode ?? null, query, rows);
  const byId = new Map(found.flatMap((section) => section.commands).map((command) => [command.id, command]));
  const sections: PaletteSection[] = found.map((section) => ({
    caption: section.heading,
    rows: section.commands.map((command) => rowOf(command, query !== "")),
  }));
  const close = () => setOpen(false);
  return (
    <Palette
      query={text}
      sections={sections}
      onQueryChange={setText}
      onClose={close}
      onRun={(row) => {
        const command = byId.get(row.id);
        if (!command) return;
        close();
        // A page command records itself; any other row is recorded here, by its family where it names a place.
        runVia("palette", () => {
          if (!command.id.startsWith("page:")) recordCommand(usageIdOf(command.id));
          command.run();
        });
      }}
      footer={
        <>
          <PrefixButtons active={prefix} onPick={setText} />
          <span className="palette__spacer" />
          <span>↩ open</span>
          <span>esc close</span>
        </>
      }
      texts={{ placeholder: prefix?.placeholder ?? "Search commands, settings, items and projects" }}
    />
  );
}
