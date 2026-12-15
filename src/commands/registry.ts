import { formatBinding, getPageCommand, overlayTakesKeys, parseBinding, recordCommand, registerPageCommands, runPageCommand, type BindingOverrides, type PageCommand } from "@burrow/ui";

export type { PageCommand } from "@burrow/ui";

/** A command family: any id under `prefix` runs `run` with the rest of the id, e.g. `go.source.<key>`; Burrow's
 *  registry knows single ids only. */
export interface PageCommandFamily {
  prefix: string;
  title: string;
  run: (argument: string) => void | Promise<void>;
}

const families = new Map<string, PageCommandFamily>();

/** Registers page commands that record each run in the usage log, with where it came from (`runVia`). */
export function registerRecorded(commands: readonly PageCommand[]): () => void {
  return registerPageCommands(
    commands.map((command) => ({
      ...command,
      run: () => {
        recordCommand(command.id);
        return command.run();
      },
    })),
  );
}

/** Adds families and returns the function that takes them out again. */
export function registerFamilies(list: readonly PageCommandFamily[]): () => void {
  for (const family of list) families.set(family.prefix, family);
  return () => {
    for (const family of list) if (families.get(family.prefix) === family) families.delete(family.prefix);
  };
}

/** A family's command for the argument after its prefix. */
function familyCommand(id: string): PageCommand | undefined {
  const family = [...families.values()].find((f) => id.startsWith(f.prefix) && id.length > f.prefix.length);
  if (!family) return undefined;
  const argument = id.slice(family.prefix.length);
  // Recorded by its family alone: the argument is a group's key, such as a folder.
  const run = () => {
    recordCommand(family.prefix.replace(/\.$/, ""));
    return family.run(argument);
  };
  return { id, title: family.title, run };
}

/** The registered command of `id`, else a family's; for the palette's rows. */
export const commandOf = (id: string): PageCommand | undefined => getPageCommand(id) ?? familyCommand(id);

/** Runs `id` as a menu item or Rust asks: a registered command by Burrow's rules (held back by an open sheet,
 *  palette or menu unless `aboveOverlays`), else a family's command while nothing is open. */
export function runMenuCommand(id: string, options?: { fromOverlay?: boolean }): boolean {
  if (getPageCommand(id)) return runPageCommand(id, options);
  const command = familyCommand(id);
  if (!command || (overlayTakesKeys() && !options?.fromOverlay)) return false;
  void command.run();
  return true;
}

/** A binding in its stored spelling (`Mod+Shift+K`); null for none or an unreadable one. */
export function storedBinding(binding: string | null | undefined): string | null {
  const chord = binding ? parseBinding(binding) : null;
  return chord ? formatBinding(chord) : null;
}

/** The owner's key for `id` when set (`null`: none), else `defaultBinding`; for commands of any window. */
export function resolveBinding(id: string, defaultBinding: string | undefined, custom: BindingOverrides): string | null {
  return storedBinding(Object.hasOwn(custom, id) ? custom[id] : defaultBinding);
}

/** Menu keys need ⌘ or ⌃, so a typed letter never reaches a menu item. */
export function hasCommandOrControl(binding: string): boolean {
  const chord = parseBinding(binding);
  return !!chord && (chord.mod || chord.ctrl);
}
