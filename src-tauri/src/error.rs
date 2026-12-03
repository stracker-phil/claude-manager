//! The app's error type and its JSON shape across the Tauri boundary (`{ kind, message, field? }`, ADR 0003).

use burrow_core::bus::BusError;
use burrow_core::error::{Classified, ErrorClass};
use burrow_core::json_file::SaveError;
use burrow_core::keybindings::KeyError;
use serde::{Deserialize, Serialize, Serializer};
use ts_rs::TS;

pub type AppResult<T> = Result<T, AppError>;

/// Every error that crosses the Tauri boundary. Serialized as `{ kind, message, field? }` so the UI can
/// branch on `kind`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AppError {
    #[error("File error: {0}")]
    Io(String),
    #[error("{0}")]
    Invalid(String),
    /// Invalid input in one form field; `field` is its path (`settings.terminalApp`).
    #[error("`{field}`: {message}")]
    InvalidField { field: String, message: String },
    #[error("{0}")]
    NotFound(String),
    /// The file changed since the edit was planned, or a file to be created already exists (ADR 0007).
    #[error("{0}")]
    Conflict(String),
    /// The place may not be written: managed settings, plugins, or the real Claude Code files in a debug build.
    #[error("{0}")]
    ReadOnly(String),
    /// A bug or a broken invariant; the message is for the log and a bug report.
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            AppError::Io(_) => ErrorKind::Io,
            AppError::Invalid(_) | AppError::InvalidField { .. } => ErrorKind::Invalid,
            AppError::NotFound(_) => ErrorKind::NotFound,
            AppError::Conflict(_) => ErrorKind::Conflict,
            AppError::ReadOnly(_) => ErrorKind::ReadOnly,
            AppError::Internal(_) => ErrorKind::Internal,
        }
    }

    pub fn field(&self) -> Option<FieldJson<'_>> {
        match self {
            AppError::InvalidField { field, message } => Some(FieldJson {
                path: field,
                message,
            }),
            _ => None,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ErrorJson {
            kind: self.kind(),
            message: self.to_string(),
            field: self.field(),
        }
        .serialize(serializer)
    }
}

/// The JSON shape of an `AppError`.
#[derive(Serialize, TS)]
#[ts(export, export_to = "src/api/types.gen.ts", rename = "AppError")]
struct ErrorJson<'a> {
    kind: ErrorKind,
    message: String,
    /// The form field the error is about (`InvalidField` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    field: Option<FieldJson<'a>>,
}

/// `message` is the error's message without the `` `path`: `` prefix.
#[derive(Serialize, TS, Debug, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts", rename = "AppErrorField")]
pub struct FieldJson<'a> {
    pub path: &'a str,
    pub message: &'a str,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Io,
    Invalid,
    NotFound,
    Conflict,
    ReadOnly,
    Internal,
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}

/// What each class of Burrow error is to the page, in Burrow's own words (`<path> could not be read or moved
/// aside, …`); an unavailable store is a read-only one.
fn from_burrow(class: ErrorClass, message: String) -> AppError {
    match class {
        ErrorClass::Io => AppError::Io(message),
        ErrorClass::InvalidInput => AppError::Invalid(message),
        ErrorClass::NotFound => AppError::NotFound(message),
        ErrorClass::Unavailable => AppError::ReadOnly(message),
        ErrorClass::Internal => AppError::Internal(message),
    }
}

burrow_core::from_burrow_errors!(AppError, from_burrow; SaveError);

/// A key change Burrow refused or didn't save; a text that names no single key is a `shortcut` field error.
impl From<KeyError> for AppError {
    fn from(e: KeyError) -> Self {
        match e {
            KeyError::NoCommand => AppError::Invalid("A shortcut needs a command".into()),
            KeyError::InvalidBinding(_) => AppError::InvalidField {
                field: "shortcut".into(),
                message: "A shortcut needs one key".into(),
            },
            KeyError::Save(e) => e.into(),
        }
    }
}

/// The bus's refusals, in its own words (`Unknown command “…”.`, `“…” isn't available right now.`); unlike a
/// read-only store, a disabled command is `invalid` to the page.
impl From<BusError> for AppError {
    fn from(e: BusError) -> Self {
        match e {
            BusError::Disabled(_) => AppError::Invalid(e.to_string()),
            BusError::Unknown(_) => from_burrow(e.class(), e.to_string()),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Invalid(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::json_store::JsonStore;
    use crate::test_support::{ReadOnlyFolder, temp_config_dir};
    use serde_json::json;

    #[test]
    fn every_variant_serializes_kind_and_message() {
        let cases = [
            (
                AppError::Io("denied".into()),
                json!({ "kind": "io", "message": "File error: denied" }),
            ),
            (
                AppError::Invalid("Not a web link".into()),
                json!({ "kind": "invalid", "message": "Not a web link" }),
            ),
            (
                AppError::NotFound("Session abc".into()),
                json!({ "kind": "not_found", "message": "Session abc" }),
            ),
            (
                AppError::Conflict("Changed on disk".into()),
                json!({ "kind": "conflict", "message": "Changed on disk" }),
            ),
            (
                AppError::ReadOnly("Managed settings".into()),
                json!({ "kind": "read_only", "message": "Managed settings" }),
            ),
            (
                AppError::Internal("broken".into()),
                json!({ "kind": "internal", "message": "broken" }),
            ),
        ];
        for (err, expected) in cases {
            assert_eq!(serde_json::to_value(&err).unwrap(), expected, "{err:?}");
        }
    }

    #[test]
    fn invalid_field_serializes_its_path_and_message_without_prefix() {
        let err = AppError::InvalidField {
            field: "settings.terminalApp".into(),
            message: "must not be empty".into(),
        };
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            json!({
                "kind": "invalid",
                "message": "`settings.terminalApp`: must not be empty",
                "field": { "path": "settings.terminalApp", "message": "must not be empty" }
            })
        );
    }

    #[test]
    fn every_variant_has_its_kind() {
        let cases = [
            (AppError::Io(String::new()), ErrorKind::Io),
            (AppError::Invalid(String::new()), ErrorKind::Invalid),
            (
                AppError::InvalidField {
                    field: "a".into(),
                    message: "b".into(),
                },
                ErrorKind::Invalid,
            ),
            (AppError::NotFound(String::new()), ErrorKind::NotFound),
            (AppError::Conflict(String::new()), ErrorKind::Conflict),
            (AppError::ReadOnly(String::new()), ErrorKind::ReadOnly),
            (AppError::Internal(String::new()), ErrorKind::Internal),
        ];
        for (err, kind) in cases {
            assert_eq!(err.kind(), kind, "{err:?}");
        }
    }

    #[test]
    fn a_key_error_becomes_the_matching_app_error() {
        assert_eq!(
            AppError::from(KeyError::NoCommand),
            AppError::Invalid("A shortcut needs a command".into())
        );
        assert_eq!(
            AppError::from(KeyError::InvalidBinding("Mod+Shift".into())),
            AppError::InvalidField {
                field: "shortcut".into(),
                message: "A shortcut needs one key".into(),
            }
        );
        let io = std::io::Error::other("disk full");
        assert_eq!(
            AppError::from(KeyError::Save(SaveError::Io(io))).kind(),
            ErrorKind::Io
        );
        assert_eq!(
            AppError::from(KeyError::Save(SaveError::ReadOnly(
                "keybindings.json".into()
            )))
            .kind(),
            ErrorKind::ReadOnly
        );
    }

    #[test]
    fn an_unreadable_file_is_an_io_error_in_burrows_words() {
        let err = AppError::from(SaveError::Unreadable("notes.json".into()));

        assert_eq!(err.kind(), ErrorKind::Io);
        assert_eq!(
            err,
            AppError::Io(
                "notes.json could not be read or moved aside, so it is not overwritten".into()
            )
        );
    }

    #[test]
    fn only_invalid_field_carries_a_field() {
        assert_eq!(AppError::Invalid("x".into()).field(), None);
        let err = AppError::InvalidField {
            field: "a.b".into(),
            message: "bad".into(),
        };
        assert_eq!(
            err.field(),
            Some(FieldJson {
                path: "a.b",
                message: "bad"
            })
        );
    }

    #[derive(serde::Serialize, serde::Deserialize, Clone, Default, PartialEq, Debug)]
    struct Doc {
        items: Vec<String>,
    }

    fn push(store: &JsonStore<Doc>, item: &str) -> AppResult<()> {
        store
            .update(|doc| doc.items.push(item.into()))
            .map_err(AppError::from)
    }

    fn items(store: &JsonStore<Doc>) -> Vec<String> {
        store.read(|doc| doc.items.clone())
    }

    #[test]
    fn a_read_only_store_refuses_an_update_with_the_read_only_kind() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        JsonStore::<Doc>::open(&path)
            .update(|doc| doc.items.push("old".into()))
            .unwrap();
        let store = JsonStore::<Doc>::open_read_only(&path, |doc| doc);

        let err = push(&store, "new").unwrap_err();

        assert_eq!(err.kind(), ErrorKind::ReadOnly);
        assert_eq!(items(&store), ["old"]);
        assert_eq!(items(&JsonStore::<Doc>::open(&path)), ["old"]);
    }

    #[test]
    fn a_save_into_a_folder_that_refuses_files_is_an_io_error_and_keeps_the_old_value() {
        let dir = temp_config_dir();
        let path = dir.path().join("doc.json");
        let store = JsonStore::<Doc>::open(&path);
        push(&store, "old").unwrap();
        let _locked = ReadOnlyFolder::lock(dir.path());

        let err = push(&store, "new").unwrap_err();

        assert_eq!(err.kind(), ErrorKind::Io);
        assert_eq!(items(&store), ["old"]);
        assert_eq!(items(&JsonStore::<Doc>::open(&path)), ["old"]);
    }

    #[test]
    fn the_buss_refusals_convert_to_their_kinds_in_its_own_words() {
        assert_eq!(
            AppError::from(BusError::Unknown("app:nope".into())),
            AppError::NotFound("Unknown command “app:nope”.".into())
        );
        assert_eq!(
            AppError::from(BusError::Disabled("app:save".into())),
            AppError::Invalid("“app:save” isn't available right now.".into())
        );
    }

    #[test]
    fn a_disabled_command_reaches_the_page_as_invalid_with_the_bus_text() {
        let err = AppError::from(BusError::Disabled("app:save".into()));

        assert_eq!(err.kind(), ErrorKind::Invalid);
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            json!({ "kind": "invalid", "message": "“app:save” isn't available right now." })
        );
    }

    #[test]
    fn io_and_json_errors_convert_to_their_variants() {
        let io: AppError = std::io::Error::other("disk full").into();
        assert_eq!(io, AppError::Io("disk full".into()));

        let parse = serde_json::from_str::<u32>("x").unwrap_err();
        let expected = AppError::Invalid(parse.to_string());
        assert_eq!(AppError::from(parse), expected);
    }
}
