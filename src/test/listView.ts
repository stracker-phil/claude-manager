import type { ListRow, ListSection, ListView, Places } from "../api";

const NO_PLACES: Places = { sources: null, types: null, files: null, item: null, file: null };

/** A list row with demo values; `patch` overrides any field. */
export function row(patch: Partial<ListRow> = {}): ListRow {
  const id = patch.id ?? "item:demo";
  return {
    id,
    path: null,
    kind: "item",
    icon: "claudeMd",
    name: "Demo",
    detail: "",
    description: "",
    depth: 0,
    figure: "",
    whenUsed: null,
    dimmed: false,
    tooltip: null,
    places: { ...NO_PLACES, item: id },
    ...patch,
  };
}

export function section(patch: Partial<ListSection> = {}): ListSection {
  const rows = patch.rows ?? [];
  return { key: "section", title: null, note: null, count: rows.length, rows, ...patch };
}

export const CLAUDE_MD_ID = "claude-md:user";
export const SKILL_ID = "skill:release-notes";
export const SHADOWED_ID = "rule:style";
export const IMPORT_ID = `import:${CLAUDE_MD_ID}:docs/style.md`;
export const FOLDER_ID = "folder:/Users/demo/.claude/skills";
export const FILE_ID = "file:/Users/demo/.claude/skills/notes.md";
export const FOLDER_PATH = "/Users/demo/.claude/skills";
export const CLAUDE_MD_PATH = "/Users/demo/.claude/CLAUDE.md";
export const SKILL_PATH = "/Users/demo/.claude/skills/release-notes/SKILL.md";

/** Sources mode: User (an item with an import, a skill with a when-used cost, a shadowed rule) and Project. */
export function listView(patch: Partial<ListView> = {}): ListView {
  return {
    title: "All Items",
    subtitle: "3 of 5 load every session · 1.1k tokens",
    all: { key: "all", label: "All Items", icon: "all", count: 5, countLabel: "5", tooltip: null },
    sidebar: [
      {
        title: null,
        groups: [
          { key: "user", label: "User", icon: "user", count: 4, countLabel: "4", tooltip: null },
          { key: "project", label: "Project", icon: "project", count: 1, countLabel: "1", tooltip: "northwind-notes" },
        ],
      },
      {
        title: "Plugins",
        groups: [{ key: "plugin:acme-tools", label: "acme-tools", icon: "plugin", count: 2, countLabel: "2", tooltip: null }],
      },
    ],
    sections: [
      section({
        key: "user",
        title: "User",
        note: "~/.claude",
        count: 3,
        rows: [
          row({
            id: CLAUDE_MD_ID,
            path: CLAUDE_MD_PATH,
            name: "CLAUDE.md",
            detail: "",
            figure: "≈ 420",
            places: { sources: "user", types: "claude-md", files: "user", item: CLAUDE_MD_ID, file: "file:/Users/demo/.claude/CLAUDE.md" },
          }),
          row({
            id: IMPORT_ID,
            path: "/Users/demo/.claude/docs/style.md",
            kind: "import",
            icon: "import",
            name: "docs/style.md",
            depth: 1,
            detail: "Not found",
            dimmed: true,
            places: { ...NO_PLACES, item: IMPORT_ID },
          }),
          row({
            id: SKILL_ID,
            path: SKILL_PATH,
            icon: "skill",
            name: "Release Notes",
            detail: "release-notes",
            figure: "≈ 90",
            whenUsed: "+1.2k when used",
            operations: ["duplicate", "move", "rename"],
            places: { sources: "user", types: "skill", files: "user", item: SKILL_ID, file: "file:/Users/demo/.claude/skills/release-notes/SKILL.md" },
          }),
          row({
            id: SHADOWED_ID,
            path: "/Users/demo/.claude/rules/style.md",
            icon: "rule",
            name: "style",
            detail: "Shadowed by style (Project)",
            dimmed: true,
            places: { sources: "user", types: "rule", files: "user", item: SHADOWED_ID, file: null },
          }),
        ],
      }),
      section({
        key: "project",
        title: "Project",
        rows: [row({ id: "agent:reviewer", path: "/Users/demo/work/northwind-notes/.claude/agents/reviewer.md", icon: "agent", name: "reviewer", figure: "≈ 60", places: { sources: "project", types: "agent", files: "project", item: "agent:reviewer", file: null } })],
      }),
    ],
    empty: null,
    ...patch,
  };
}

/** Files mode: a folder with one file below it and one file beside it. */
export function filesView(patch: Partial<ListView> = {}): ListView {
  return listView({
    sections: [
      section({
        key: "user",
        title: "User",
        rows: [
          row({ id: FOLDER_ID, path: FOLDER_PATH, kind: "folder", icon: "folder", name: "skills", figure: "1", newFile: true, places: NO_PLACES }),
          row({ id: FILE_ID, path: "/Users/demo/.claude/skills/notes.md", kind: "file", icon: "file", name: "notes.md", depth: 1, detail: "Not loaded", newFile: true, places: { ...NO_PLACES, file: FILE_ID } }),
          row({ id: "file:/Users/demo/.claude/CLAUDE.md", path: CLAUDE_MD_PATH, kind: "file", icon: "file", name: "CLAUDE.md", figure: "≈ 420", places: { ...NO_PLACES, file: "file:/Users/demo/.claude/CLAUDE.md" } }),
        ],
      }),
    ],
    ...patch,
  });
}
