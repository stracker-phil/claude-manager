//! Cuts one entry out of a JSON text and leaves every other byte as it is: Claude Code rewrites `.claude.json`
//! all the time, and an owner's `.mcp.json` keeps its own layout (ADR 0047). The result must parse and equal the
//! parsed text with that entry removed; otherwise nothing is cut.

use serde_json::Value;

use crate::error::{AppError, AppResult};

/// One step into a JSON value: a member of an object or an element of an array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key<'a> {
    Member(&'a str),
    Index(usize),
}

/// `text` without the entry at `path`; `not_found` when there is none, `invalid` when `text` isn't JSON.
pub fn remove(text: &str, path: &[Key]) -> AppResult<String> {
    let mut expected: Value = serde_json::from_str(text)
        .map_err(|e| AppError::Invalid(format!("The file isn't valid JSON: {e}")))?;
    if !remove_value(&mut expected, path) {
        return Err(not_found());
    }
    let (from, to) = Scanner { text, at: 0 }.cut(path)?;
    let result = format!("{}{}", &text[..from], &text[to..]);
    match serde_json::from_str::<Value>(&result) {
        Ok(value) if value == expected => Ok(result),
        _ => Err(AppError::Internal(
            "The entry couldn't be cut out without changing the rest of the file".into(),
        )),
    }
}

/// The value at `path` in `root`; `None` when there is none.
pub fn value_at<'v>(root: &'v Value, path: &[Key]) -> Option<&'v Value> {
    path.iter().try_fold(root, |value, key| match key {
        Key::Member(name) => value.as_object()?.get(*name),
        Key::Index(index) => value.as_array()?.get(*index),
    })
}

fn remove_value(root: &mut Value, path: &[Key]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };
    let parent = parents.iter().try_fold(root, |value, key| match key {
        Key::Member(name) => value.as_object_mut()?.get_mut(*name),
        Key::Index(index) => value.as_array_mut()?.get_mut(*index),
    });
    match (parent, last) {
        (Some(Value::Object(map)), Key::Member(name)) => map.shift_remove(*name).is_some(),
        (Some(Value::Array(items)), Key::Index(index)) if *index < items.len() => {
            items.remove(*index);
            true
        }
        _ => false,
    }
}

fn not_found() -> AppError {
    AppError::NotFound("The entry is no longer in the file".into())
}

fn malformed() -> AppError {
    AppError::Invalid("The file isn't valid JSON".into())
}

/// An entry of an object or array: its bytes from the key (or the element) to the end of its value.
struct Entry {
    start: usize,
    end: usize,
    key: Option<String>,
    value_start: usize,
}

struct Scanner<'t> {
    text: &'t str,
    at: usize,
}

impl Scanner<'_> {
    /// The byte range to remove for the entry at `path`, starting from the value at `self.at`.
    fn cut(&mut self, path: &[Key]) -> AppResult<(usize, usize)> {
        let (key, rest) = path.split_first().ok_or_else(not_found)?;
        let (open, close, entries) = self.entries()?;
        let position = entries
            .iter()
            .enumerate()
            .position(|(index, entry)| match key {
                Key::Member(name) => entry.key.as_deref() == Some(*name),
                Key::Index(wanted) => entry.key.is_none() && index == *wanted,
            })
            .ok_or_else(not_found)?;
        if !rest.is_empty() {
            self.at = entries[position].value_start;
            return self.cut(rest);
        }
        let entry = &entries[position];
        // The next entry takes this one's place and indentation; the last one goes with the comma after the
        // entry before it; the only one leaves the container empty.
        Ok(match (entries.get(position + 1), position.checked_sub(1)) {
            (Some(next), _) => (entry.start, next.start),
            (None, Some(before)) => (entries[before].end, entry.end),
            (None, None) => (open + 1, close),
        })
    }

    /// The object or array at `self.at`: where it opens and closes, and its entries.
    fn entries(&mut self) -> AppResult<(usize, usize, Vec<Entry>)> {
        self.skip_space();
        let open = self.at;
        let (is_object, closing) = match self.peek() {
            Some(b'{') => (true, b'}'),
            Some(b'[') => (false, b']'),
            _ => return Err(not_found()),
        };
        self.at += 1;
        let mut entries = Vec::new();
        loop {
            self.skip_space();
            if self.peek() == Some(closing) {
                return Ok((open, self.at, entries));
            }
            if !entries.is_empty() {
                self.expect(b',')?;
                self.skip_space();
            }
            let start = self.at;
            let key = if is_object {
                let key_end = self.skip_string()?;
                let key: String =
                    serde_json::from_str(&self.text[start..key_end]).map_err(|_| malformed())?;
                self.skip_space();
                self.expect(b':')?;
                self.skip_space();
                Some(key)
            } else {
                None
            };
            let value_start = self.at;
            let end = self.skip_value()?;
            entries.push(Entry {
                start,
                end,
                key,
                value_start,
            });
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn expect(&mut self, byte: u8) -> AppResult<()> {
        if self.peek() != Some(byte) {
            return Err(malformed());
        }
        self.at += 1;
        Ok(())
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    /// Past the string at `self.at`; where it ends.
    fn skip_string(&mut self) -> AppResult<usize> {
        self.expect(b'"')?;
        loop {
            match self.peek().ok_or_else(malformed)? {
                b'\\' => self.at += 2,
                b'"' => {
                    self.at += 1;
                    return Ok(self.at);
                }
                _ => self.at += 1,
            }
        }
    }

    /// Past the value at `self.at`; where it ends.
    fn skip_value(&mut self) -> AppResult<usize> {
        match self.peek().ok_or_else(malformed)? {
            b'"' => self.skip_string(),
            b'{' | b'[' => {
                let (_, close, _) = self.entries()?;
                self.at = close + 1;
                Ok(self.at)
            }
            _ => {
                while matches!(
                    self.peek(),
                    Some(byte) if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'+' | b'.')
                ) {
                    self.at += 1;
                }
                Ok(self.at)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::error::ErrorKind;

    const OBJECT: &str =
        "{\n  \"alpha\": 1,\n  \"beta\": { \"x\": true },\n  \"gamma\": [1, 2]\n}\n";

    const SERVERS: &str = "{\n  \"projects\": {\n    \"/work/app\": {\n      \"mcpServers\": {\n        \"docs-search\": { \"command\": \"npx\" },\n        \"issue-tracker\": { \"url\": \"https://mcp.example.com/issues\" }\n      },\n      \"allowedTools\": []\n    }\n  }\n}\n";

    const LIST: &str = "{\n  \"items\": [\n    \"one\",\n    \"two\",\n    \"three\"\n  ]\n}\n";

    fn removed(text: &str, path: &[Key]) -> String {
        remove(text, path).unwrap()
    }

    #[test]
    fn a_first_member_goes_up_to_the_start_of_the_next_which_takes_its_place() {
        assert_eq!(
            removed(OBJECT, &[Key::Member("alpha")]),
            "{\n  \"beta\": { \"x\": true },\n  \"gamma\": [1, 2]\n}\n"
        );
    }

    #[test]
    fn a_middle_member_goes_up_to_the_start_of_the_next() {
        assert_eq!(
            removed(OBJECT, &[Key::Member("beta")]),
            "{\n  \"alpha\": 1,\n  \"gamma\": [1, 2]\n}\n"
        );
    }

    #[test]
    fn a_last_member_goes_with_the_comma_after_the_one_before_it() {
        assert_eq!(
            removed(OBJECT, &[Key::Member("gamma")]),
            "{\n  \"alpha\": 1,\n  \"beta\": { \"x\": true }\n}\n"
        );
    }

    #[test]
    fn the_only_member_leaves_an_empty_object() {
        assert_eq!(
            removed("{\n  \"alpha\": 1\n}\n", &[Key::Member("alpha")]),
            "{}\n"
        );
    }

    #[test]
    fn a_nested_member_is_cut_without_touching_its_surroundings() {
        fn path(name: &str) -> [Key<'_>; 4] {
            [
                Key::Member("projects"),
                Key::Member("/work/app"),
                Key::Member("mcpServers"),
                Key::Member(name),
            ]
        }

        assert_eq!(
            removed(SERVERS, &path("docs-search")),
            "{\n  \"projects\": {\n    \"/work/app\": {\n      \"mcpServers\": {\n        \"issue-tracker\": { \"url\": \"https://mcp.example.com/issues\" }\n      },\n      \"allowedTools\": []\n    }\n  }\n}\n"
        );
        assert_eq!(
            removed(SERVERS, &path("issue-tracker")),
            "{\n  \"projects\": {\n    \"/work/app\": {\n      \"mcpServers\": {\n        \"docs-search\": { \"command\": \"npx\" }\n      },\n      \"allowedTools\": []\n    }\n  }\n}\n"
        );
    }

    #[test]
    fn the_only_nested_member_leaves_an_empty_object_in_place() {
        let text = "{\n  \"mcpServers\": {\n    \"docs-search\": { \"command\": \"npx\" }\n  },\n  \"theme\": \"dark\"\n}\n";

        assert_eq!(
            removed(
                text,
                &[Key::Member("mcpServers"), Key::Member("docs-search")]
            ),
            "{\n  \"mcpServers\": {},\n  \"theme\": \"dark\"\n}\n"
        );
    }

    #[test]
    fn array_elements_go_by_index() {
        for (index, expected) in [
            (
                0,
                "{\n  \"items\": [\n    \"two\",\n    \"three\"\n  ]\n}\n",
            ),
            (
                1,
                "{\n  \"items\": [\n    \"one\",\n    \"three\"\n  ]\n}\n",
            ),
            (2, "{\n  \"items\": [\n    \"one\",\n    \"two\"\n  ]\n}\n"),
        ] {
            assert_eq!(
                removed(LIST, &[Key::Member("items"), Key::Index(index)]),
                expected,
                "{index}"
            );
        }
    }

    #[test]
    fn the_only_element_leaves_an_empty_array() {
        assert_eq!(
            removed(
                "{\n  \"items\": [\n    \"one\"\n  ]\n}\n",
                &[Key::Member("items"), Key::Index(0)]
            ),
            "{\n  \"items\": []\n}\n"
        );
    }

    #[test]
    fn a_root_array_loses_its_elements_too() {
        assert_eq!(removed("[1, 2, 3]", &[Key::Index(1)]), "[1, 3]");
    }

    #[test]
    fn braces_commas_and_escaped_quotes_inside_strings_do_not_end_an_entry() {
        let text = "{\n  \"note\": \"has } and ], and \\\"quoted\\\" , commas\",\n  \"target\": { \"path\": \"C:\\\\dir\\\\\" },\n  \"last\": 1\n}\n";

        assert_eq!(
            removed(text, &[Key::Member("target")]),
            "{\n  \"note\": \"has } and ], and \\\"quoted\\\" , commas\",\n  \"last\": 1\n}\n"
        );
        assert_eq!(
            removed(text, &[Key::Member("note")]),
            "{\n  \"target\": { \"path\": \"C:\\\\dir\\\\\" },\n  \"last\": 1\n}\n"
        );
    }

    #[test]
    fn a_key_named_like_the_wanted_one_inside_a_string_value_is_not_mistaken_for_it() {
        let text = "{\"description\": \"{\\\"mcpServers\\\": {\\\"x\\\": 1}}\", \"mcpServers\": {\"x\": 1, \"y\": 2}}";

        let result = removed(text, &[Key::Member("mcpServers"), Key::Member("x")]);

        assert_eq!(
            result,
            "{\"description\": \"{\\\"mcpServers\\\": {\\\"x\\\": 1}}\", \"mcpServers\": {\"y\": 2}}"
        );
    }

    #[test]
    fn a_member_is_found_by_its_unescaped_key() {
        let text = "{\"a\\\"b\": 1, \"c\": 2}";

        assert_eq!(removed(text, &[Key::Member("a\"b")]), "{\"c\": 2}");
    }

    #[test]
    fn compact_json_keeps_its_one_line() {
        for (name, expected) in [
            ("a", "{\"b\":2,\"c\":3}"),
            ("b", "{\"a\":1,\"c\":3}"),
            ("c", "{\"a\":1,\"b\":2}"),
        ] {
            assert_eq!(
                removed("{\"a\":1,\"b\":2,\"c\":3}", &[Key::Member(name)]),
                expected,
                "{name}"
            );
        }
        assert_eq!(removed("{\"a\":1}", &[Key::Member("a")]), "{}");
    }

    #[test]
    fn windows_line_endings_stay_as_they_were() {
        let text = "{\r\n  \"a\": 1,\r\n  \"b\": 2,\r\n  \"c\": 3\r\n}\r\n";

        for (name, expected) in [
            ("a", "{\r\n  \"b\": 2,\r\n  \"c\": 3\r\n}\r\n"),
            ("b", "{\r\n  \"a\": 1,\r\n  \"c\": 3\r\n}\r\n"),
            ("c", "{\r\n  \"a\": 1,\r\n  \"b\": 2\r\n}\r\n"),
        ] {
            assert_eq!(removed(text, &[Key::Member(name)]), expected, "{name}");
        }
    }

    #[test]
    fn a_missing_entry_is_not_found() {
        for path in [
            vec![Key::Member("delta")],
            vec![Key::Member("gamma"), Key::Index(2)],
            vec![Key::Member("alpha"), Key::Member("x")],
            vec![Key::Member("beta"), Key::Member("y")],
            vec![Key::Index(0)],
            vec![],
        ] {
            let err = remove(OBJECT, &path).unwrap_err();

            assert_eq!(err.kind(), ErrorKind::NotFound, "{path:?}");
        }
    }

    #[test]
    fn text_that_is_not_json_is_invalid() {
        for text in ["", "not json", "{\"a\": ", "{\"a\": 1,}"] {
            let err = remove(text, &[Key::Member("a")]).unwrap_err();

            assert_eq!(err.kind(), ErrorKind::Invalid, "{text:?}");
        }
    }

    #[test]
    fn value_at_follows_members_and_indexes() {
        let root = json!({ "servers": { "docs-search": { "args": ["-y", "pkg"] } } });
        let args = [
            Key::Member("servers"),
            Key::Member("docs-search"),
            Key::Member("args"),
        ];

        assert_eq!(value_at(&root, &args), Some(&json!(["-y", "pkg"])));
        assert_eq!(
            value_at(&root, &[args[0], args[1], args[2], Key::Index(1)]),
            Some(&json!("pkg"))
        );
        assert_eq!(value_at(&root, &[]), Some(&root));
    }

    #[test]
    fn value_at_is_none_where_the_path_does_not_exist() {
        let root = json!({ "servers": { "docs-search": [1] }, "name": "x" });

        for path in [
            vec![Key::Member("missing")],
            vec![Key::Member("servers"), Key::Index(0)],
            vec![
                Key::Member("servers"),
                Key::Member("docs-search"),
                Key::Index(1),
            ],
            vec![Key::Member("name"), Key::Member("x")],
        ] {
            assert_eq!(value_at(&root, &path), None, "{path:?}");
        }
    }
}
