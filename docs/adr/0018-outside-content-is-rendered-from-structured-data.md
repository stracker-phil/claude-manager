# 0018. Outside content is rendered from structured data and acted on only by id

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `untrusted-content`); reference
implementation: Taskboard ADR 0027.

## Context

Plugins, marketplaces and synced skills bring Markdown, frontmatter and settings written by others; some
contain raw HTML, links and image references.

## Decision

Rust parses Markdown into a block tree (headings, paragraphs, lists, code, tables, links) that the page
renders with React; raw HTML in a file is shown as text; links open only over https through `open_url`; images
are shown as their alt text and path, never loaded. The webview never writes: it sends drafts to be planned,
applies plans by id (ADR 0015) and runs commands by id.

- Rejected: rendering Markdown to HTML in the page.
- Rejected: DOMPurify over generated HTML.
- Rejected: loading local images by path.

## Consequences

- A hostile skill can't script the window.
- Rich content beyond the block tree (e.g. Mermaid) needs its own record.
