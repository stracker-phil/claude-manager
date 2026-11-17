//! Field-level repair for the stores (ADR 0013): a value of the wrong shape falls back to its default instead
//! of failing the whole file, which would move the file aside and lose every other field.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};

/// `#[serde(deserialize_with = "lenient")]`: the field's default when its value doesn't parse.
pub fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// Like `lenient`, but a value that doesn't parse falls back to `fallback` (a field whose default isn't the type's).
pub fn lenient_or<'de, D, T>(deserializer: D, fallback: T) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or(fallback))
}

/// `#[serde(deserialize_with = "lenient_list")]`: the entries that parse; a value that is no list is empty.
pub fn lenient_list<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let serde_json::Value::Array(entries) = value else {
        return Ok(Vec::new());
    };
    Ok(entries
        .into_iter()
        .filter_map(|entry| T::deserialize(entry).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Deserialize, Debug, PartialEq)]
    struct Doc {
        #[serde(deserialize_with = "lenient")]
        count: u32,
        #[serde(deserialize_with = "lenient")]
        name: String,
        #[serde(deserialize_with = "lenient_list")]
        numbers: Vec<u32>,
    }

    fn parse(value: serde_json::Value) -> Doc {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn well_shaped_values_are_kept() {
        assert_eq!(
            parse(json!({ "count": 3, "name": "demo", "numbers": [1, 2] })),
            Doc {
                count: 3,
                name: "demo".into(),
                numbers: vec![1, 2]
            }
        );
    }

    #[test]
    fn a_value_of_the_wrong_shape_becomes_the_default() {
        let doc = parse(json!({ "count": "many", "name": 7, "numbers": [] }));
        assert_eq!(doc.count, 0);
        assert_eq!(doc.name, "");
    }

    #[test]
    fn a_list_keeps_only_the_entries_that_parse() {
        let doc = parse(json!({ "count": 1, "name": "a", "numbers": [1, "x", -2, null, 4] }));
        assert_eq!(doc.numbers, vec![1, 4]);
    }

    #[test]
    fn a_value_that_is_no_list_becomes_an_empty_list() {
        for value in [json!("text"), json!(5), json!(null), json!({ "a": 1 })] {
            let doc = parse(json!({ "count": 1, "name": "a", "numbers": value.clone() }));
            assert_eq!(doc.numbers, Vec::<u32>::new(), "{value}");
        }
    }
}
