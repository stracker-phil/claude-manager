/** Where the page shows an issue when it isn't a frontmatter key's row. Rust names the body and a whole text the same
 *  (`edits::draft::BODY_FIELD`, `TEXT_FIELD`); `facts` and `unplaced` are the page's own fallbacks. */
export const ISSUE_PLACE = {
  name: "name",
  description: "description",
  body: "body",
  text: "text",
  facts: "facts",
  unplaced: "unplaced",
} as const;
