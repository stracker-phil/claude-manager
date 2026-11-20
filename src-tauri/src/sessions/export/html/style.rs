//! The exported page's look, in its own palette: the file is read outside the app.

pub const STYLE: &str = r#"
:root { color-scheme: light dark; --bg: #f4f4f2; --card: #ffffff; --bar: #e9e9e6; --text: #1f2328; --muted: #6e7781;
  --prompt: #0a7d5a; --mark: #b35900; --line: #d8d8d4; --result: #f2f2ef; --code: #0550ae; --string: #116329;
  --keyword: #8250df; --function: #8a5a00; --type: #953800; }
@media (prefers-color-scheme: dark) {
  :root { --bg: #111214; --card: #1b1d21; --bar: #24272c; --text: #e6e6e3; --muted: #8b929b;
    --prompt: #4fd1a5; --mark: #f0a35c; --line: #2f333a; --result: #15171a; --code: #79c0ff; --string: #7ee2a8;
    --keyword: #d2a8ff; --function: #e3b341; --type: #ffa657; }
}
* { box-sizing: border-box; }
body { margin: 0; padding: 32px 16px; background: var(--bg); color: var(--text);
  font: 13px/1.55 ui-monospace, "SF Mono", Menlo, Consolas, monospace; }
.console { max-width: 920px; margin: 0 auto; border: 1px solid var(--line); border-radius: 10px; background: var(--card);
  overflow: hidden; box-shadow: 0 8px 30px rgb(0 0 0 / 0.12); }
.bar { display: flex; align-items: center; gap: 8px; padding: 10px 14px; background: var(--bar);
  border-bottom: 1px solid var(--line); }
.dot { width: 11px; height: 11px; border-radius: 50%; background: var(--line); }
.title { margin-left: 8px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta { margin-left: auto; color: var(--muted); white-space: nowrap; }
.screen { padding: 18px 20px 22px; }
.turn + .turn, .compaction + .turn, .turn + .compaction { margin-top: 18px; }
.row { display: flex; gap: 10px; }
.row + .row { margin-top: 6px; }
.mark { flex: none; width: 1ch; }
.text { min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
.prompt .mark, .prompt .text { color: var(--prompt); font-weight: 600; }
.answer .mark, .tool .mark { color: var(--mark); }
.activity, .aside { color: var(--muted); }
.tool b { font-weight: 600; }
.result { margin: 4px 0 0 calc(1ch + 10px); padding: 8px 10px; border-radius: 6px; background: var(--result);
  color: var(--muted); white-space: pre-wrap; overflow-wrap: anywhere; }
.text code { color: var(--code); font: inherit; }
.text strong { color: var(--mark); font-weight: 600; }
.prompt .text strong { color: inherit; }
pre.code { margin: 6px 0; padding: 8px 10px; border-radius: 6px; background: var(--result); color: var(--text);
  font: inherit; font-weight: 400; white-space: pre-wrap; overflow-wrap: anywhere; }
.hl-comment { color: var(--muted); font-style: italic; }
.hl-string { color: var(--string); }
.hl-number { color: var(--code); }
.hl-keyword { color: var(--keyword); }
.hl-function { color: var(--function); }
.hl-type { color: var(--type); }
summary { list-style: none; cursor: pointer; color: var(--muted); font-weight: 400; }
summary::-webkit-details-marker { display: none; }
summary:hover { color: var(--text); }
.fold > .folded, .fold .less, .fold:has(input:checked) .more { display: none; }
.fold:has(input:checked) > .folded { display: block; }
.fold:has(input:checked) .less { display: inline; }
.fold > label { display: inline-block; margin: 4px 0; cursor: pointer; color: var(--muted); font-weight: 400;
  text-decoration: underline dotted; }
.fold > label:hover, .fold > label:has(input:focus-visible) { color: var(--text); }
.fold input { position: absolute; opacity: 0; width: 1px; height: 1px; }
table.md { margin: 6px 0; border-collapse: collapse; white-space: normal; }
table.md th, table.md td { padding: 3px 10px; border: 1px solid var(--line); text-align: left; vertical-align: top; }
table.md th { font-weight: 600; background: var(--result); }
table.md .center { text-align: center; }
table.md .right { text-align: right; }
details.paste { margin: 4px 0; }
details.paste > summary { display: inline-block; padding: 0 8px; border: 1px solid var(--line); border-radius: 4px; }
details.paste > summary::before { content: "▸ "; }
details.paste[open] > summary::before { content: "▾ "; }
.pasted { margin-top: 4px; padding: 6px 10px; border-left: 2px solid var(--line); color: var(--text); font-weight: 400; }
.compaction { display: flex; align-items: center; gap: 10px; color: var(--muted); }
.compaction::before, .compaction::after { content: ""; flex: 1; border-top: 1px dashed var(--line); }
"#;
