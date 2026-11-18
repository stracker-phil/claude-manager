//! The wire format: one JSON line per connection, a bare `IpcMessage` (one-way) or an
//! `IpcRequest` answered with an `IpcReply`.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorKind};
use crate::store::ui::SidebarMode;

/// Every request another process can make. Each CLI subcommand is one message; `remote::handle`
/// dispatches them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IpcMessage {
    /// Another launch: bring the window to the front unless `hidden`.
    Activate {
        #[serde(default)]
        hidden: bool,
    },
    Error {
        message: String,
    },
    /// Shows the window; `focus` also brings it to the front.
    Show {
        focus: bool,
    },
    Quit,
    Status,
    /// Opens the folder `project` as the project (`None` keeps the open one), in the profile folder `profile`
    /// (`None` keeps the open one), and brings the window to the front. Both paths are absolute.
    Open {
        project: Option<PathBuf>,
        profile: Option<PathBuf>,
    },
    /// The list of a mode (`sources`, `types`, `files`), narrowed by `filter`: a sidebar group's key or label
    /// (a type alias in Types mode), else search text.
    List {
        mode: SidebarMode,
        filter: Option<String>,
    },
    /// Selects the item of the type `item_type` (a type id) named `name` in the window; `edit` opens the editor.
    Item {
        #[serde(rename = "itemType")]
        item_type: String,
        name: String,
        #[serde(default)]
        edit: bool,
    },
    /// Selects the file at the absolute `path` in Files mode.
    File {
        path: PathBuf,
    },
    /// The session preview of the open environment.
    Session,
    /// The open environment's totals, insights and breakdown.
    Environment,
    /// Launch Claude Code in the open environment (`claude:launch`).
    Launch,
    /// Every command the app can run now, with its key and whether it is enabled.
    Commands,
    /// Runs the bus command `id`, as its menu item does.
    RunCommand {
        id: String,
    },
    /// Runs JavaScript in a window (used by scripts/dev to drive the UI).
    #[cfg(debug_assertions)]
    Eval {
        js: String,
    },
    /// Replaces the demo world (`claude-manager dev seed`); refused without `yes`.
    #[cfg(debug_assertions)]
    DevSeed {
        #[serde(default)]
        yes: bool,
    },
    /// Writes a PNG of a window's web view to the absolute `path` (`claude-manager dev snapshot`); `window` is a
    /// window label, the main window when missing.
    #[cfg(debug_assertions)]
    DevSnapshot {
        path: PathBuf,
        #[serde(default)]
        window: Option<String>,
    },
}

impl IpcMessage {
    /// A message for the launch queue (`launch::LaunchQueue`) rather than a request to run: another launch, an
    /// error to show, or Show. A hidden launch counts but leaves the page nothing.
    pub fn is_launch(&self) -> bool {
        matches!(
            self,
            IpcMessage::Activate { .. } | IpcMessage::Error { .. } | IpcMessage::Show { .. }
        )
    }

    /// The message type for logs; never its contents.
    pub fn kind(&self) -> &'static str {
        match self {
            IpcMessage::Activate { .. } => "Activate",
            IpcMessage::Error { .. } => "Error",
            IpcMessage::Show { .. } => "Show",
            IpcMessage::Quit => "Quit",
            IpcMessage::Status => "Status",
            IpcMessage::Open { .. } => "Open",
            IpcMessage::List { .. } => "List",
            IpcMessage::Item { .. } => "Item",
            IpcMessage::File { .. } => "File",
            IpcMessage::Session => "Session",
            IpcMessage::Environment => "Environment",
            IpcMessage::Launch => "Launch",
            IpcMessage::Commands => "Commands",
            IpcMessage::RunCommand { .. } => "RunCommand",
            #[cfg(debug_assertions)]
            IpcMessage::Eval { .. } => "Eval",
            #[cfg(debug_assertions)]
            IpcMessage::DevSeed { .. } => "DevSeed",
            #[cfg(debug_assertions)]
            IpcMessage::DevSnapshot { .. } => "DevSnapshot",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IpcRequest {
    pub id: String,
    pub message: IpcMessage,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub struct IpcReply {
    pub id: String,
    pub ok: bool,
    pub result: serde_json::Value,
    pub error: Option<IpcError>,
}

impl IpcReply {
    pub(super) fn new(id: String, outcome: HandlerResult) -> Self {
        match outcome {
            Ok(result) => Self {
                id,
                ok: true,
                result,
                error: None,
            },
            Err(error) => Self {
                id,
                ok: false,
                result: serde_json::Value::Null,
                error: Some(error),
            },
        }
    }

    pub fn into_result(self) -> HandlerResult {
        if self.ok {
            Ok(self.result)
        } else {
            Err(self
                .error
                .unwrap_or_else(|| IpcError::new(ErrorKind::Io, "The request failed")))
        }
    }
}

/// Why a request failed, as its sender sees it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct IpcError {
    pub kind: ErrorKind,
    pub message: String,
}

impl IpcError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl From<AppError> for IpcError {
    fn from(e: AppError) -> Self {
        Self::new(e.kind(), e.to_string())
    }
}

/// What handling a message produced: a JSON result, or an error for the sender.
pub type HandlerResult = Result<serde_json::Value, IpcError>;

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Incoming {
    Request(IpcRequest),
    OneWay(IpcMessage),
}

/// The answer to a one-way message.
pub(super) const ACK: &str = "ok";
/// Longer lines get no answer.
pub const MAX_MESSAGE_BYTES: u64 = 64 * 1024;
/// How long either side waits for the other.
pub(super) const CLIENT_TIMEOUT: Duration = Duration::from_secs(5);
