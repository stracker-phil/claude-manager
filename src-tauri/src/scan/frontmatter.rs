//! YAML frontmatter of Claude Code's Markdown files (skills, agents, commands, rules, output styles, memory
//! notes), ordered and read by the bundled schema.

use serde_json::Value;

use super::item::{Field, ItemType};
use super::schema::schema;

const FENCE: &str = "---";

/// A Markdown file split into its frontmatter and body. A broken frontmatter still yields the body, with no
/// fields and the reason in `error`.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub fields: Vec<Field>,
    pub body: String,
    pub error: Option<String>,
}

/// Splits `text` and parses its frontmatter as YAML; fields come in schema order for `item_type`, then the
/// unknown ones in file order. Text without a leading `---` line has no frontmatter.
pub fn parse(text: &str, item_type: ItemType) -> Parsed {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some((block, body)) = split(text) else {
        let unclosed = first_line(text).trim_end() == FENCE;
        return Parsed {
            fields: Vec::new(),
            body: text.to_string(),
            error: unclosed.then(|| "The frontmatter has no closing `---` line".to_string()),
        };
    };
    let (fields, error) = match parse_block(block) {
        Ok(map) => (ordered(map, item_type), None),
        Err(message) => (Vec::new(), Some(message)),
    };
    Parsed {
        fields,
        body: body.to_string(),
        error,
    }
}

/// Where a file's frontmatter lies, as byte offsets into the text as written (a leading byte order mark
/// included): the YAML between the fences, and where the body starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sections {
    pub block: std::ops::Range<usize>,
    pub body: usize,
}

/// The frontmatter's place in `text`; `None` without a closed `---` block.
pub fn sections(text: &str) -> Option<Sections> {
    let bom = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let (block, body) = split(&text[bom..])?;
    let start = block.as_ptr() as usize - text.as_ptr() as usize;
    let body_start = body.as_ptr() as usize - text.as_ptr() as usize;
    Some(Sections {
        block: start..start + block.len(),
        body: body_start,
    })
}

/// `(frontmatter, body)` when `text` opens with a `---` line and closes it with another.
fn split(text: &str) -> Option<(&str, &str)> {
    let first = first_line(text);
    if first.trim_end() != FENCE {
        return None;
    }
    let rest = &text[(first.len() + 1).min(text.len())..];
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == FENCE {
            return Some((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    None
}

fn first_line(text: &str) -> &str {
    text.split('\n').next().unwrap_or("")
}

fn parse_block(block: &str) -> Result<serde_json::Map<String, Value>, String> {
    match serde_yaml_ng::from_str::<Value>(block) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(Value::Null) => Ok(serde_json::Map::new()),
        Ok(_) => Err("The frontmatter isn't a list of `key: value` fields".into()),
        Err(e) => Err(format!("The frontmatter isn't valid YAML: {e}")),
    }
}

fn ordered(mut map: serde_json::Map<String, Value>, item_type: ItemType) -> Vec<Field> {
    let known: Vec<Field> = schema()
        .fields(item_type)
        .iter()
        .filter_map(|spec| {
            map.shift_remove(&spec.key).map(|value| Field {
                key: spec.key.clone(),
                value,
            })
        })
        .collect();
    known
        .into_iter()
        .chain(map.into_iter().map(|(key, value)| Field { key, value }))
        .collect()
}

fn value<'a>(fields: &'a [Field], key: &str) -> Option<&'a Value> {
    fields
        .iter()
        .find(|field| field.key == key)
        .map(|field| &field.value)
}

/// A field as one line of text: lists joined with ", ", numbers and booleans as written; empty when missing.
pub fn text(fields: &[Field], key: &str) -> String {
    match value(fields, key) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Array(values)) => values
            .iter()
            .map(scalar_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Some(Value::Null) | None => String::new(),
        Some(other) => scalar_text(other),
    }
}

/// A list field (YAML list or comma-separated text) as its entries, trimmed, empty ones dropped.
pub fn list(fields: &[Field], key: &str) -> Vec<String> {
    match value(fields, key) {
        Some(Value::Array(values)) => values
            .iter()
            .map(scalar_text)
            .filter(|text| !text.is_empty())
            .collect(),
        Some(Value::String(text)) => split_list(text),
        _ => Vec::new(),
    }
}

/// Whether `entry` survives being written into comma-separated text: it has no comma `split_list` splits at.
pub fn is_one_entry(entry: &str) -> bool {
    top_level_parts(entry).len() == 1
}

/// The entries of comma-separated `text`, trimmed, empty ones dropped. A comma inside braces or parentheses
/// belongs to its entry: `src/**/*.{ts,tsx}` is one glob and `Bash(git add, git commit)` one tool.
pub fn split_list(text: &str) -> Vec<String> {
    top_level_parts(text)
        .into_iter()
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(String::from)
        .collect()
}

/// `text` cut at each comma outside braces and parentheses.
fn top_level_parts(text: &str) -> Vec<&str> {
    let mut entries = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (index, c) in text.char_indices() {
        match c {
            '{' | '(' => depth += 1,
            '}' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                entries.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    entries.push(&text[start..]);
    entries
}

/// A boolean field; `true` or `"true"` count.
pub fn flag(fields: &[Field], key: &str) -> bool {
    match value(fields, key) {
        Some(Value::Bool(on)) => *on,
        Some(Value::String(text)) => text.trim().eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn keys(parsed: &Parsed) -> Vec<&str> {
        parsed
            .fields
            .iter()
            .map(|field| field.key.as_str())
            .collect()
    }

    fn fields_of(yaml: &str) -> Vec<Field> {
        parse(&format!("---\n{yaml}\n---\n"), ItemType::Skill).fields
    }

    #[test]
    fn text_without_a_frontmatter_is_all_body() {
        let parsed = parse("Just text\n---\nmore\n", ItemType::Skill);

        assert_eq!(
            parsed,
            Parsed {
                fields: Vec::new(),
                body: "Just text\n---\nmore\n".into(),
                error: None,
            }
        );
    }

    #[test]
    fn a_leading_byte_order_mark_is_ignored() {
        let parsed = parse("\u{feff}---\nname: demo\n---\nBody", ItemType::Skill);

        assert_eq!(
            parsed.fields,
            vec![Field {
                key: "name".into(),
                value: json!("demo")
            }]
        );
        assert_eq!(parsed.body, "Body");
        assert_eq!(parsed.error, None);
    }

    #[test]
    fn an_empty_frontmatter_has_no_fields() {
        let parsed = parse("---\n---\nBody", ItemType::Skill);

        assert_eq!(
            parsed,
            Parsed {
                fields: Vec::new(),
                body: "Body".into(),
                error: None,
            }
        );
    }

    #[test]
    fn an_unclosed_frontmatter_is_an_error_and_the_whole_text_is_the_body() {
        let text = "---\nname: demo\nBody";

        assert_eq!(
            parse(text, ItemType::Skill),
            Parsed {
                fields: Vec::new(),
                body: text.into(),
                error: Some("The frontmatter has no closing `---` line".into()),
            }
        );
    }

    #[test]
    fn invalid_yaml_is_an_error_with_no_fields_and_the_body_after_the_block() {
        let parsed = parse("---\nname: [unclosed\n---\nBody", ItemType::Skill);

        assert!(parsed.fields.is_empty());
        assert_eq!(parsed.body, "Body");
        assert!(
            parsed
                .error
                .as_deref()
                .is_some_and(|error| error.starts_with("The frontmatter isn't valid YAML: ")),
            "{:?}",
            parsed.error
        );
    }

    #[test]
    fn a_block_that_is_not_a_mapping_is_an_error() {
        for block in ["just text", "- one\n- two", "42"] {
            let parsed = parse(&format!("---\n{block}\n---\nBody"), ItemType::Skill);

            assert!(parsed.fields.is_empty(), "{block}");
            assert_eq!(parsed.body, "Body", "{block}");
            assert_eq!(
                parsed.error.as_deref(),
                Some("The frontmatter isn't a list of `key: value` fields"),
                "{block}"
            );
        }
    }

    #[test]
    fn windows_line_endings_work() {
        let parsed = parse("---\r\nname: demo\r\n---\r\nBody\r\n", ItemType::Skill);

        assert_eq!(
            parsed.fields,
            vec![Field {
                key: "name".into(),
                value: json!("demo")
            }]
        );
        assert_eq!(parsed.body, "Body\r\n");
        assert_eq!(parsed.error, None);
    }

    #[test]
    fn schema_fields_come_first_then_unknown_ones_in_file_order() {
        let parsed = parse(
            "---\nzeta: 1\ndescription: Does things\nname: demo\nalpha: 2\n---\n",
            ItemType::Skill,
        );

        assert_eq!(keys(&parsed), vec!["name", "description", "zeta", "alpha"]);
        assert_eq!(parsed.error, None);
    }

    #[test]
    fn the_schema_knows_skill_fields_in_display_order_and_none_for_claude_md() {
        let skill_keys: Vec<&str> = schema()
            .fields(ItemType::Skill)
            .iter()
            .take(2)
            .map(|spec| spec.key.as_str())
            .collect();

        assert_eq!(skill_keys, vec!["name", "description"]);
        assert!(schema().fields(ItemType::ClaudeMd).is_empty());
    }

    #[test]
    fn text_is_one_line_with_lists_joined_and_scalars_as_written() {
        let fields =
            fields_of("a: '  padded  '\nb: [Read, Grep]\nc: 3\nd: true\ne:\nf: [x, '', y]");

        for (key, expected) in [
            ("a", "padded"),
            ("b", "Read, Grep"),
            ("c", "3"),
            ("d", "true"),
            ("e", ""),
            ("f", "x, y"),
            ("missing", ""),
        ] {
            assert_eq!(text(&fields, key), expected, "{key}");
        }
    }

    #[test]
    fn a_list_field_takes_a_yaml_list_or_comma_separated_text() {
        let fields = fields_of("a: [src/**, ' docs/** ']\nb: 'src/**, docs/**,, '\nc: 5");

        for (key, expected) in [
            ("a", vec!["src/**", "docs/**"]),
            ("b", vec!["src/**", "docs/**"]),
            ("c", vec![]),
            ("missing", vec![]),
        ] {
            assert_eq!(list(&fields, key), expected, "{key}");
        }
    }

    #[test]
    fn a_list_field_given_as_text_keeps_commas_inside_braces_and_parentheses() {
        let fields =
            fields_of("a: 'src/**/*.{ts,tsx}, docs/**'\nb: 'Bash(git add, git commit), Read'");

        assert_eq!(list(&fields, "a"), ["src/**/*.{ts,tsx}", "docs/**"]);
        assert_eq!(list(&fields, "b"), ["Bash(git add, git commit)", "Read"]);
    }

    #[test]
    fn comma_separated_text_splits_into_trimmed_entries_without_empty_ones() {
        for (input, expected) in [
            ("a, b ,c", vec!["a", "b", "c"]),
            (" a ,, b, ", vec!["a", "b"]),
            ("single", vec!["single"]),
            ("", vec![]),
            (" , ", vec![]),
            ("a), b", vec!["a)", "b"]),
            ("}}, a", vec!["}}", "a"]),
            ("a(b, c", vec!["a(b, c"]),
        ] {
            assert_eq!(split_list(input), expected, "{input:?}");
        }
    }

    #[test]
    fn an_entry_is_one_entry_unless_writing_it_as_text_would_split_it() {
        for (entry, expected) in [
            ("src/**/*.{ts,tsx}", true),
            ("Bash(git add, git commit)", true),
            ("Read", true),
            ("a, b", false),
            ("", true),
            ("Read,", false),
            (", a", false),
            (" , ", false),
            ("{a,b", true),
        ] {
            assert_eq!(is_one_entry(entry), expected, "{entry:?}");
        }
    }

    #[test]
    fn a_flag_is_on_for_true_and_the_text_true() {
        let fields = fields_of("a: true\nb: 'true'\nc: 'TRUE'\nd: false\ne: 'yes'\nf: 1");

        for (key, expected) in [
            ("a", true),
            ("b", true),
            ("c", true),
            ("d", false),
            ("e", false),
            ("f", false),
            ("missing", false),
        ] {
            assert_eq!(flag(&fields, key), expected, "{key}");
        }
    }
}
