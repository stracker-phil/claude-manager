//! Changing a frontmatter block in place: only the lines of the fields that changed are written again; every
//! other line (unknown fields, comments, quoting, blank lines) stays as it was. A new field goes after the field
//! the schema lists before it.

use std::collections::HashMap;

use serde_json::{Map, Value};

use super::body::with_line_endings;
use crate::error::{AppError, AppResult};

/// One field to write: its new value, or `None` to remove it.
pub struct FieldEdit {
    pub key: String,
    pub value: Option<Value>,
}

/// A top-level field's lines in the block: the key line and its indented or list lines, without the blank lines
/// after them.
struct Span {
    key: String,
    start: usize,
    end: usize,
}

fn spans(block: &str) -> Vec<Span> {
    let mut found = Vec::new();
    let mut current: Option<Span> = None;
    let mut offset = 0;
    for line in block.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with([' ', '\t', '-']) {
            if let Some(span) = current.as_mut() {
                span.end = offset;
            }
            continue;
        }
        found.extend(current.take());
        if line.starts_with('#') {
            continue;
        }
        if let Some(key) = key_of(line) {
            current = Some(Span {
                key,
                start,
                end: offset,
            });
        }
    }
    found.extend(current);
    found
}

fn key_of(line: &str) -> Option<String> {
    let (key, _) = line.split_once(':')?;
    let key = key.trim();
    let unquoted = key
        .strip_prefix('"')
        .and_then(|k| k.strip_suffix('"'))
        .or_else(|| key.strip_prefix('\'').and_then(|k| k.strip_suffix('\'')))
        .unwrap_or(key);
    Some(unquoted.to_string())
}

/// `key: value` as YAML lines, list entries indented below the key.
fn field_lines(key: &str, value: &Value, crlf: bool) -> AppResult<String> {
    let mut map = Map::new();
    map.insert(key.to_string(), value.clone());
    mapping_lines(&map, crlf)
}

fn mapping_lines(map: &Map<String, Value>, crlf: bool) -> AppResult<String> {
    if map.is_empty() {
        return Ok(String::new());
    }
    let yaml = serde_yaml_ng::to_string(map)
        .map_err(|e| AppError::Internal(format!("Couldn't write the frontmatter: {e}")))?;
    let indented: String = yaml
        .split_inclusive('\n')
        .map(|line| {
            if line.starts_with("- ") {
                format!("  {line}")
            } else {
                line.to_string()
            }
        })
        .collect();
    Ok(with_line_endings(&indented, crlf))
}

/// A block list written again with the entry lines it already had kept as they are (their quoting and
/// indentation); new entries follow the quoting the others use. `None` when `span` isn't a block list.
fn list_keeping_lines(span: &str, items: &[Value], crlf: bool) -> Option<String> {
    let (head, entries) = existing_entries(span)?;
    let indent = entries.first().map_or("  ", |(line, _)| {
        &line[..line.len() - line.trim_start().len()]
    });
    let double_quoted = entries
        .iter()
        .any(|(line, _)| line.trim_start()[1..].trim_start().starts_with('"'));
    let newline = if crlf { "\r\n" } else { "\n" };
    let mut out = head.to_string();
    if !out.ends_with('\n') {
        out.push_str(newline);
    }
    for item in items {
        let text = scalar_text(item)?;
        match entries.iter().find(|(_, existing)| *existing == text) {
            Some((line, _)) => {
                out.push_str(line);
                if !line.ends_with('\n') {
                    out.push_str(newline);
                }
            }
            None => {
                let plain = serde_yaml_ng::to_string(&text).ok()?;
                let plain = plain.trim_end();
                let scalar = if double_quoted && plain.starts_with('\'') {
                    serde_json::to_string(&text).ok()?
                } else {
                    plain.to_string()
                };
                out.push_str(&format!("{indent}- {scalar}{newline}"));
            }
        }
    }
    Some(out)
}

/// The key line of a block list and its entry lines with their values; `None` when `span` isn't a block list
/// of scalars.
fn existing_entries(span: &str) -> Option<(&str, Vec<(&str, String)>)> {
    let mut lines = span.split_inclusive('\n');
    let head = lines.next()?;
    let (_, inline) = head.split_once(':')?;
    if !inline.trim().is_empty() {
        return None;
    }
    let entries = lines
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let rest = line.trim_start().strip_prefix('-')?;
            let value: Value = serde_yaml_ng::from_str(rest).ok()?;
            Some((line, scalar_text(&value)?))
        })
        .collect::<Option<_>>()?;
    Some((head, entries))
}

fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        _ => None,
    }
}

enum Anchor {
    Before(usize),
    After(usize),
    End,
}

/// The new lines of the fields `edits` change: replacements by span index, and new fields with their place.
struct Changes {
    replaced: HashMap<usize, String>,
    inserted: Vec<(Anchor, String)>,
}

/// `block` with `edits` applied; `order` is the schema's field order, for placing new fields.
pub fn patch(block: &str, edits: &[FieldEdit], order: &[&str], crlf: bool) -> AppResult<String> {
    let spans = spans(block);
    let changes = changes(block, &spans, edits, order, crlf)?;
    Ok(assemble(block, &spans, &changes, crlf))
}

fn changes(
    block: &str,
    spans: &[Span],
    edits: &[FieldEdit],
    order: &[&str],
    crlf: bool,
) -> AppResult<Changes> {
    let index_of = |key: &str| spans.iter().position(|span| span.key == key);
    let mut changes = Changes {
        replaced: HashMap::new(),
        inserted: Vec::new(),
    };
    for edit in edits {
        let text = match &edit.value {
            Some(value) => field_lines(&edit.key, value, crlf)?,
            None => String::new(),
        };
        if let Some(at) = index_of(&edit.key) {
            let span = &spans[at];
            let kept = match &edit.value {
                Some(Value::Array(items)) => {
                    list_keeping_lines(&block[span.start..span.end], items, crlf)
                }
                _ => None,
            };
            changes.replaced.insert(at, kept.unwrap_or(text));
        } else if !text.is_empty() {
            changes
                .inserted
                .push((anchor(&edit.key, order, &index_of), text));
        }
    }
    Ok(changes)
}

/// `block` with each changed span replaced and the new fields placed around the spans they anchor to.
fn assemble(block: &str, spans: &[Span], changes: &Changes, crlf: bool) -> String {
    let inserted = &changes.inserted;
    let mut out = String::new();
    let mut pos = 0;
    for (at, span) in spans.iter().enumerate() {
        out.push_str(&block[pos..span.start]);
        push_inserts(
            &mut out,
            inserted,
            |a| matches!(a, Anchor::Before(i) if *i == at),
        );
        match changes.replaced.get(&at) {
            Some(text) => out.push_str(text),
            None => out.push_str(&block[span.start..span.end]),
        }
        push_inserts(
            &mut out,
            inserted,
            |a| matches!(a, Anchor::After(i) if *i == at),
        );
        pos = span.end;
    }
    out.push_str(&block[pos..]);
    if !out.is_empty()
        && !out.ends_with('\n')
        && inserted.iter().any(|(a, _)| matches!(a, Anchor::End))
    {
        out.push_str(if crlf { "\r\n" } else { "\n" });
    }
    push_inserts(&mut out, inserted, |a| matches!(a, Anchor::End));
    out
}

fn push_inserts(out: &mut String, inserted: &[(Anchor, String)], here: impl Fn(&Anchor) -> bool) {
    for (anchor, text) in inserted {
        if here(anchor) {
            out.push_str(text);
        }
    }
}

/// After the nearest field the schema lists before `key`, else before the nearest it lists after, else at the end.
fn anchor(key: &str, order: &[&str], index_of: &impl Fn(&str) -> Option<usize>) -> Anchor {
    let Some(at) = order.iter().position(|k| *k == key) else {
        return Anchor::End;
    };
    if let Some(span) = order[..at].iter().rev().find_map(|k| index_of(k)) {
        return Anchor::After(span);
    }
    if let Some(span) = order[at + 1..].iter().find_map(|k| index_of(k)) {
        return Anchor::Before(span);
    }
    Anchor::End
}

/// A whole block written anew from `fields` in order; the fallback when patching in place doesn't read back as
/// intended.
pub fn serialize(fields: &[(String, Value)], crlf: bool) -> AppResult<String> {
    let map: Map<String, Value> = fields.iter().cloned().collect();
    mapping_lines(&map, crlf)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const ORDER: [&str; 4] = ["name", "description", "tools", "model"];

    fn set(key: &str, value: Value) -> FieldEdit {
        FieldEdit {
            key: key.into(),
            value: Some(value),
        }
    }

    fn remove(key: &str) -> FieldEdit {
        FieldEdit {
            key: key.into(),
            value: None,
        }
    }

    fn patched(block: &str, edits: &[FieldEdit]) -> String {
        patch(block, edits, &ORDER, false).unwrap()
    }

    fn read(block: &str) -> Value {
        serde_yaml_ng::from_str(block).unwrap()
    }

    #[test]
    fn a_block_without_edits_comes_back_byte_for_byte() {
        for block in [
            "name: demo\ndescription: Does things\n",
            "# top\nname: \"demo\"   # trailing\n\n\ndescription: 'a: b'\n# end\n",
            "tools:\n- Read\n-   Grep\nmodel: sonnet\n",
            "description: |\n  line one\n\n  line two\nmodel: sonnet\n",
            "",
        ] {
            assert_eq!(patched(block, &[]), block, "{block:?}");
        }
    }

    #[test]
    fn a_changed_field_is_written_again_with_its_block_scalar_lines() {
        let block = "# top\ndescription: |\n  line one\n  line two\nmodel: sonnet\n";

        assert_eq!(
            patched(block, &[set("description", json!("One line"))]),
            "# top\ndescription: One line\nmodel: sonnet\n"
        );
    }

    #[test]
    fn a_multi_line_value_is_written_as_a_block_scalar_that_reads_back() {
        let out = patched(
            "name: demo\nmodel: sonnet\n",
            &[set("description", json!("line one\nline two"))],
        );

        assert_eq!(
            read(&out),
            json!({ "name": "demo", "model": "sonnet", "description": "line one\nline two" })
        );
        assert!(out.starts_with("name: demo\n"), "{out}");
        assert!(out.contains("model: sonnet\n"), "{out}");
    }

    #[test]
    fn a_removed_field_takes_its_lines_and_leaves_the_comments_around_it() {
        let block = "# top\nname: demo\ntools:\n  - Read\n# about model\nmodel: sonnet\n";

        assert_eq!(
            patched(block, &[remove("name"), remove("tools")]),
            "# top\n# about model\nmodel: sonnet\n"
        );
        assert_eq!(patched(block, &[remove("color")]), block);
    }

    #[test]
    fn windows_line_endings_are_kept_for_replaced_and_new_lines() {
        let out = patch(
            "name: demo\r\nmodel: sonnet\r\n",
            &[set("model", json!("opus")), set("description", json!("D"))],
            &ORDER,
            true,
        )
        .unwrap();

        assert_eq!(out, "name: demo\r\ndescription: D\r\nmodel: opus\r\n");
    }

    #[test]
    fn a_field_the_schema_does_not_list_goes_to_the_end_after_a_missing_final_line_break() {
        assert_eq!(
            patched("name: demo", &[set("x-extra", json!(1))]),
            "name: demo\nx-extra: 1\n"
        );
        assert_eq!(
            patch("name: demo", &[set("x-extra", json!(1))], &ORDER, true).unwrap(),
            "name: demo\r\nx-extra: 1\r\n"
        );
    }

    #[test]
    fn a_list_keeps_the_lines_of_the_entries_it_still_has_and_adds_new_ones() {
        let block = "tools:\n    - \"Read\"\n    - Grep # why\nmodel: sonnet\n";

        assert_eq!(
            patched(block, &[set("tools", json!(["Read", "Grep", "Edit"]))]),
            "tools:\n    - \"Read\"\n    - Grep # why\n    - Edit\nmodel: sonnet\n"
        );
        assert_eq!(
            patched(block, &[set("tools", json!(["Grep"]))]),
            "tools:\n    - Grep # why\nmodel: sonnet\n"
        );
    }

    #[test]
    fn a_new_list_entry_follows_the_quoting_of_the_others() {
        let double = "tools:\n  - \"Read\"\n";
        let single = "tools:\n  - 'Read'\n";

        assert_eq!(
            patched(double, &[set("tools", json!(["Read", "*.ts"]))]),
            "tools:\n  - \"Read\"\n  - \"*.ts\"\n"
        );
        assert_eq!(
            patched(single, &[set("tools", json!(["Read", "*.ts"]))]),
            "tools:\n  - 'Read'\n  - '*.ts'\n"
        );
    }

    #[test]
    fn list_lines_keep_windows_endings() {
        let out = patch(
            "tools:\r\n  - Read\r\n  - Grep\r\n",
            &[set("tools", json!(["Read", "Grep", "Edit"]))],
            &ORDER,
            true,
        )
        .unwrap();

        assert_eq!(out, "tools:\r\n  - Read\r\n  - Grep\r\n  - Edit\r\n");
    }

    #[test]
    fn an_inline_list_becomes_a_block_list() {
        assert_eq!(
            patched(
                "tools: [Read, Grep]\n",
                &[set("tools", json!(["Read", "Grep", "Edit"]))]
            ),
            "tools:\n  - Read\n  - Grep\n  - Edit\n"
        );
    }

    #[test]
    fn a_new_field_goes_after_its_schema_predecessor_before_its_successor_or_at_the_end() {
        for (block, edits, expected) in [
            (
                "name: demo\nx-extra: 1\n",
                vec![set("description", json!("D"))],
                "name: demo\ndescription: D\nx-extra: 1\n",
            ),
            (
                "description: D\nx-extra: 1\n",
                vec![set("name", json!("demo"))],
                "name: demo\ndescription: D\nx-extra: 1\n",
            ),
            (
                "x-extra: 1\n",
                vec![set("name", json!("demo"))],
                "x-extra: 1\nname: demo\n",
            ),
            (
                "description: D\n",
                vec![set("name", json!("demo")), set("model", json!("opus"))],
                "name: demo\ndescription: D\nmodel: opus\n",
            ),
            (
                "name: demo\n",
                vec![set("description", json!("D")), set("tools", json!("Read"))],
                "name: demo\ndescription: D\ntools: Read\n",
            ),
            (
                "",
                vec![set("name", json!("demo")), set("model", json!("opus"))],
                "name: demo\nmodel: opus\n",
            ),
        ] {
            assert_eq!(patched(block, &edits), expected, "{block:?}");
        }
    }

    #[test]
    fn a_block_is_written_anew_from_its_fields_in_order_with_lists_indented() {
        let fields = vec![
            ("name".to_string(), json!("demo")),
            ("tools".to_string(), json!(["Read", "Grep"])),
        ];

        assert_eq!(
            serialize(&fields, false).unwrap(),
            "name: demo\ntools:\n  - Read\n  - Grep\n"
        );
        assert_eq!(
            serialize(&fields, true).unwrap(),
            "name: demo\r\ntools:\r\n  - Read\r\n  - Grep\r\n"
        );
        assert_eq!(serialize(&[], false).unwrap(), "");
    }
}
