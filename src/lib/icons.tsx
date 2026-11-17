import {
  Bot,
  Brain,
  Building,
  Cloud,
  CornerDownRight,
  File,
  FileText,
  Folder,
  FolderGit2,
  FolderLock,
  Layers,
  NotebookPen,
  Palette,
  Plug,
  Puzzle,
  ScrollText,
  Server,
  SlidersHorizontal,
  Sparkles,
  SquareSlash,
  User,
  Webhook,
  type LucideIcon,
} from "lucide-react";
import type { Icon } from "../api";

const ICONS: Record<Icon, LucideIcon> = {
  all: Layers,
  managed: Building,
  synced: Cloud,
  user: User,
  project: FolderGit2,
  projectLocal: FolderLock,
  memory: Brain,
  plugin: Puzzle,
  connectors: Plug,
  claudeMd: FileText,
  rule: ScrollText,
  skill: Sparkles,
  agent: Bot,
  command: SquareSlash,
  hook: Webhook,
  mcpServer: Server,
  outputStyle: Palette,
  settings: SlidersHorizontal,
  memoryNote: NotebookPen,
  folder: Folder,
  file: File,
  import: CornerDownRight,
};

/** The item types' icons, drawn in their type's color (`--type-<type>`, styles/icons.css). Hooks and settings
 *  files, which cost nothing in context, sources, folders and files stay neutral. */
const TYPE_TINTS: Partial<Record<Icon, string>> = {
  claudeMd: "claude-md",
  rule: "rule",
  memoryNote: "memory-note",
  skill: "skill",
  command: "command",
  agent: "agent",
  outputStyle: "output-style",
  mcpServer: "mcp-server",
};

/** The icon Rust names for a sidebar group or a list row. */
export function GlyphIcon({ icon, size = 16 }: { icon: Icon; size?: number }) {
  const Glyph = ICONS[icon];
  const tint = TYPE_TINTS[icon];
  return <Glyph size={size} className={tint && `type-icon type-icon--${tint}`} aria-hidden />;
}
