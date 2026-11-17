import { markdownKeymap, markdownLanguage } from "@codemirror/lang-markdown";
import { codeFolding, foldService, Language, LanguageSupport, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { Prec, type EditorState } from "@codemirror/state";
import { keymap } from "@codemirror/view";
import { tagHighlighter, tags } from "@lezer/highlight";
import type { MarkdownConfig, MarkdownParser } from "@lezer/markdown";

/** Syntax as classes; `editing.css` gives them the palette's `--md-*` colors. */
const markdownClasses = tagHighlighter([
  { tag: tags.heading, class: "syntax-heading" },
  { tag: tags.strong, class: "syntax-strong" },
  { tag: tags.emphasis, class: "syntax-emphasis" },
  { tag: tags.strikethrough, class: "syntax-strike" },
  { tag: [tags.link, tags.url], class: "syntax-link" },
  { tag: tags.monospace, class: "syntax-code" },
  { tag: tags.quote, class: "syntax-quote" },
  { tag: [tags.processingInstruction, tags.meta, tags.contentSeparator, tags.comment, tags.labelName], class: "syntax-meta" },
]);

const FENCE = "---";

/** A `---` block on the document's first line, up to the closing `---`, as one meta node (lang-markdown has none). */
const frontmatter: MarkdownConfig = {
  defineNodes: [{ name: "Frontmatter", block: true, style: tags.meta }],
  parseBlock: [
    {
      name: "Frontmatter",
      before: "HorizontalRule",
      parse(cx, line) {
        if (cx.lineStart !== 0 || line.text.trimEnd() !== FENCE) return false;
        let end = line.text.length;
        while (cx.nextLine()) {
          end = cx.lineStart + line.text.length;
          if (line.text.trimEnd() === FENCE) {
            cx.nextLine();
            break;
          }
        }
        cx.addElement(cx.elt("Frontmatter", 0, end));
        return true;
      },
    },
  ],
};

const ATX_HEADING = /^ATXHeading(\d)$/;

/** The level of the heading the line at `pos` starts, or null. */
function headingLevel(state: EditorState, pos: number): number | null {
  const tree = syntaxTree(state);
  for (let node: ReturnType<typeof tree.resolveInner> | null = tree.resolveInner(pos, 1); node; node = node.parent) {
    const level = ATX_HEADING.exec(node.name)?.[1];
    if (level) return Number(level);
  }
  return null;
}

/** A heading folds its section: up to the next heading of the same or a higher level. */
const headingFolding = foldService.of((state, lineStart, lineEnd) => {
  const level = headingLevel(state, lineStart);
  if (!level) return null;
  let end = state.doc.length;
  for (let number = state.doc.lineAt(lineStart).number + 1; number <= state.doc.lines; number++) {
    const next = headingLevel(state, state.doc.line(number).from);
    if (next && next <= level) {
      end = state.doc.line(number - 1).to;
      break;
    }
  }
  return end > lineEnd ? { from: lineEnd, to: end } : null;
});

/**
 * GitHub-flavored Markdown with the frontmatter node. Built from `markdownLanguage` rather than `markdown()`, whose
 * inline HTML support would bundle the HTML, CSS and JavaScript parsers; reusing its data keeps lang-markdown's
 * list commands working.
 */
const markdownSource = new Language(markdownLanguage.data, (markdownLanguage.parser as MarkdownParser).configure([frontmatter]), [], "markdown");

/** Markdown colors, list continuation on ↵, and folding by heading (⌥⌘[ and ⌥⌘]). */
export const markdownSyntax = new LanguageSupport(markdownSource, [
  syntaxHighlighting(markdownClasses),
  Prec.high(keymap.of(markdownKeymap)),
  headingFolding,
  codeFolding(),
]);
