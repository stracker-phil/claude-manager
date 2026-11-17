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

/** The icon Rust names for a sidebar group or a list row. */
export function GlyphIcon({ icon, size = 16 }: { icon: Icon; size?: number }) {
  const Glyph = ICONS[icon];
  return <Glyph size={size} aria-hidden />;
}
