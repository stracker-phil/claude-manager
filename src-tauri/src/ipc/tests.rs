use std::path::{Path, PathBuf};

use burrow_core::instance::InstanceLock;
use burrow_core::ipc::Handler;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use super::*;
use crate::error::{AppError, ErrorKind};
use crate::test_support::temp_config_dir;

struct Answering {
    seen: mpsc::UnboundedSender<IpcMessage>,
}

impl Handler for Answering {
    type Message = IpcMessage;
    type Result = serde_json::Value;
    type Error = IpcError;

    fn kind(message: &IpcMessage) -> &'static str {
        message.kind()
    }

    async fn handle(&self, message: IpcMessage) -> HandlerResult {
        let _ = self.seen.send(message.clone());
        match message {
            IpcMessage::Error { message } => Err(IpcError::new(
                ErrorKind::Invalid,
                format!("failed: {message}"),
            )),
            other => Ok(serde_json::json!({ "handled": other.kind() })),
        }
    }

    fn malformed(&self) -> IpcError {
        unknown_request()
    }
}

fn unknown_request() -> IpcError {
    IpcError::unknown_request(ErrorKind::Invalid, "Claude Manager")
}

struct Served {
    socket: PathBuf,
    seen: mpsc::UnboundedReceiver<IpcMessage>,
    _lock: InstanceLock,
}

fn serve_answering(dir: &Path) -> Served {
    let socket = dir.join("claude-manager.sock");
    let lock = burrow_core::instance::lock(dir, "claude-manager.lock")
        .unwrap()
        .unwrap();
    let listener = burrow_core::ipc::bind(&socket, &lock).unwrap();
    let (seen_tx, seen) = mpsc::unbounded_channel();
    tokio::spawn(burrow_core::ipc::serve(
        listener,
        Answering { seen: seen_tx },
        TIMEOUT,
    ));
    Served {
        socket,
        seen,
        _lock: lock,
    }
}

async fn ask(socket: &Path, message: IpcMessage) -> HandlerResult {
    let socket = socket.to_path_buf();
    tokio::task::spawn_blocking(move || {
        burrow_core::ipc::request::<_, serde_json::Value, IpcError>(&socket, &message, TIMEOUT)
    })
    .await
    .unwrap()
    .unwrap()
    .expect("an instance is listening")
}

/// Sends raw bytes and returns the text the server writes before closing.
async fn raw_text(socket: &Path, bytes: &[u8]) -> String {
    let mut stream = tokio::net::UnixStream::connect(socket).await.unwrap();
    stream.write_all(bytes).await.unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.unwrap();
    reply
}

/// Sends raw bytes and returns the reply line the server writes before closing, as JSON.
async fn raw_reply(socket: &Path, bytes: &[u8]) -> serde_json::Value {
    serde_json::from_str(raw_text(socket, bytes).await.trim()).unwrap()
}

fn activate() -> IpcMessage {
    IpcMessage::Activate { hidden: false }
}

#[tokio::test]
async fn successful_request_is_answered_with_the_handler_result() {
    let dir = temp_config_dir();
    let served = serve_answering(dir.path());

    let result = ask(&served.socket, activate()).await;

    assert_eq!(result, Ok(serde_json::json!({ "handled": "Activate" })));
}

#[tokio::test]
async fn failing_request_is_answered_with_the_handler_error() {
    let dir = temp_config_dir();
    let served = serve_answering(dir.path());

    let result = ask(
        &served.socket,
        IpcMessage::Error {
            message: "x".into(),
        },
    )
    .await;

    assert_eq!(result, Err(IpcError::new(ErrorKind::Invalid, "failed: x")));
}

#[tokio::test]
async fn replies_carry_the_error_kind_and_message_on_the_wire() {
    let dir = temp_config_dir();
    let served = serve_answering(dir.path());

    let reply = raw_reply(
        &served.socket,
        b"{\"id\":\"7\",\"message\":{\"type\":\"error\",\"message\":\"x\"}}\n",
    )
    .await;

    assert_eq!(
        reply,
        serde_json::json!({
            "id": "7",
            "ok": false,
            "result": null,
            "error": { "kind": "invalid", "message": "failed: x" }
        })
    );
}

#[tokio::test]
async fn messages_round_trip_through_the_socket() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());

    for message in [
        IpcMessage::Show { focus: true },
        IpcMessage::Show { focus: false },
        IpcMessage::Activate { hidden: true },
        IpcMessage::Status,
        IpcMessage::Quit,
        activate(),
    ] {
        ask(&served.socket, message.clone()).await.unwrap();
        assert_eq!(served.seen.recv().await, Some(message));
    }
}

#[tokio::test]
async fn malformed_line_gets_the_unknown_request_error_and_reaches_no_handler() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());

    let reply = raw_reply(&served.socket, b"{\"type\": nope\n").await;

    assert_eq!(
        reply,
        serde_json::json!({
            "id": "",
            "ok": false,
            "result": null,
            "error": {
                "kind": "invalid",
                "message": "The running Claude Manager does not know this request; it may be older than this command"
            }
        })
    );

    ask(&served.socket, activate()).await.unwrap();
    assert_eq!(served.seen.recv().await, Some(activate()));
}

#[tokio::test]
async fn request_with_an_unknown_message_type_gets_the_unknown_request_error_under_its_id() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());

    let reply = raw_reply(
        &served.socket,
        b"{\"id\":\"42\",\"message\":{\"type\":\"fromTheFuture\"}}\n",
    )
    .await;

    assert_eq!(
        reply,
        serde_json::json!({
            "id": "42",
            "ok": false,
            "result": null,
            "error": { "kind": "invalid", "message": unknown_request().message }
        })
    );

    ask(&served.socket, activate()).await.unwrap();
    assert_eq!(served.seen.recv().await, Some(activate()));
}

#[tokio::test]
async fn one_way_message_is_acknowledged_even_when_its_handler_fails() {
    let dir = temp_config_dir();
    let mut served = serve_answering(dir.path());
    let failing = IpcMessage::Error {
        message: "x".into(),
    };

    let reply = raw_text(&served.socket, b"{\"type\":\"error\",\"message\":\"x\"}\n").await;

    assert_eq!(reply, "ok\n");
    assert_eq!(served.seen.recv().await, Some(failing));
}

#[test]
fn ipc_error_displays_only_its_message() {
    for kind in [ErrorKind::Invalid, ErrorKind::NotFound, ErrorKind::Io] {
        let error = IpcError::new(kind, "No such window");
        assert_eq!(error.to_string(), "No such window", "{kind:?}");
    }
}

#[test]
fn messages_have_their_wire_shape() {
    let mut cases = vec![
        (
            IpcMessage::Activate { hidden: true },
            serde_json::json!({ "type": "activate", "hidden": true }),
        ),
        (
            IpcMessage::Error {
                message: "boom".into(),
            },
            serde_json::json!({ "type": "error", "message": "boom" }),
        ),
        (
            IpcMessage::Show { focus: true },
            serde_json::json!({ "type": "show", "focus": true }),
        ),
        (
            IpcMessage::Show { focus: false },
            serde_json::json!({ "type": "show", "focus": false }),
        ),
        (IpcMessage::Quit, serde_json::json!({ "type": "quit" })),
        (IpcMessage::Status, serde_json::json!({ "type": "status" })),
    ];
    #[cfg(debug_assertions)]
    cases.push((
        IpcMessage::Eval { js: "1 + 1".into() },
        serde_json::json!({ "type": "eval", "js": "1 + 1" }),
    ));
    for (message, wire) in cases {
        assert_eq!(serde_json::to_value(&message).unwrap(), wire, "{wire}");
        assert_eq!(
            serde_json::from_value::<IpcMessage>(wire.clone()).unwrap(),
            message,
            "{wire}"
        );
    }
}

#[test]
fn command_line_messages_have_their_wire_shapes() {
    use crate::store::ui::SidebarMode;
    use std::path::PathBuf;

    for (message, wire) in [
        (
            IpcMessage::Open {
                project: Some(PathBuf::from("/w/shop")),
                profile: None,
            },
            serde_json::json!({ "type": "open", "project": "/w/shop", "profile": null }),
        ),
        (
            IpcMessage::Open {
                project: None,
                profile: Some(PathBuf::from("/w/home/.claude-work")),
            },
            serde_json::json!({ "type": "open", "project": null, "profile": "/w/home/.claude-work" }),
        ),
        (
            IpcMessage::List {
                mode: SidebarMode::Types,
                filter: Some("skill".into()),
            },
            serde_json::json!({ "type": "list", "mode": "types", "filter": "skill" }),
        ),
        (
            IpcMessage::List {
                mode: SidebarMode::Sources,
                filter: None,
            },
            serde_json::json!({ "type": "list", "mode": "sources", "filter": null }),
        ),
        (
            IpcMessage::Item {
                item_type: "mcp-server".into(),
                name: "x".into(),
                edit: true,
            },
            serde_json::json!({ "type": "item", "itemType": "mcp-server", "name": "x", "edit": true }),
        ),
        (
            IpcMessage::File {
                path: PathBuf::from("/w/shop/CLAUDE.md"),
            },
            serde_json::json!({ "type": "file", "path": "/w/shop/CLAUDE.md" }),
        ),
        (
            IpcMessage::Session,
            serde_json::json!({ "type": "session" }),
        ),
        (
            IpcMessage::Environment,
            serde_json::json!({ "type": "environment" }),
        ),
        (IpcMessage::Launch, serde_json::json!({ "type": "launch" })),
        (
            IpcMessage::Commands,
            serde_json::json!({ "type": "commands" }),
        ),
        (
            IpcMessage::RunCommand {
                id: "app:settings:shortcuts".into(),
            },
            serde_json::json!({ "type": "runCommand", "id": "app:settings:shortcuts" }),
        ),
    ] {
        assert_eq!(serde_json::to_value(&message).unwrap(), wire, "{wire}");
        assert_eq!(
            serde_json::from_value::<IpcMessage>(wire.clone()).unwrap(),
            message,
            "{wire}"
        );
    }
}

#[test]
fn command_line_messages_default_what_the_wire_leaves_out() {
    use crate::store::ui::SidebarMode;

    for (wire, message) in [
        (
            serde_json::json!({ "type": "open" }),
            IpcMessage::Open {
                project: None,
                profile: None,
            },
        ),
        (
            serde_json::json!({ "type": "list", "mode": "files" }),
            IpcMessage::List {
                mode: SidebarMode::Files,
                filter: None,
            },
        ),
        (
            serde_json::json!({ "type": "item", "itemType": "skill", "name": "x" }),
            IpcMessage::Item {
                item_type: "skill".into(),
                name: "x".into(),
                edit: false,
            },
        ),
    ] {
        assert_eq!(
            serde_json::from_value::<IpcMessage>(wire.clone()).unwrap(),
            message,
            "{wire}"
        );
    }
}

#[test]
fn command_line_message_kinds_name_the_type() {
    use crate::store::ui::SidebarMode;
    use std::path::PathBuf;

    for (message, kind) in [
        (
            IpcMessage::Open {
                project: None,
                profile: None,
            },
            "Open",
        ),
        (
            IpcMessage::List {
                mode: SidebarMode::Sources,
                filter: None,
            },
            "List",
        ),
        (
            IpcMessage::Item {
                item_type: "skill".into(),
                name: "x".into(),
                edit: false,
            },
            "Item",
        ),
        (
            IpcMessage::File {
                path: PathBuf::from("/w/a.md"),
            },
            "File",
        ),
        (IpcMessage::Session, "Session"),
        (IpcMessage::Environment, "Environment"),
        (IpcMessage::Launch, "Launch"),
        (IpcMessage::Commands, "Commands"),
        (
            IpcMessage::RunCommand {
                id: "project:close".into(),
            },
            "RunCommand",
        ),
    ] {
        assert_eq!(message.kind(), kind, "{message:?}");
    }
}

#[cfg(debug_assertions)]
#[test]
fn dev_seed_has_its_wire_shape_and_kind() {
    for (yes, wire) in [
        (true, serde_json::json!({ "type": "devSeed", "yes": true })),
        (
            false,
            serde_json::json!({ "type": "devSeed", "yes": false }),
        ),
    ] {
        let message = IpcMessage::DevSeed { yes };
        assert_eq!(serde_json::to_value(&message).unwrap(), wire, "{wire}");
        assert_eq!(
            serde_json::from_value::<IpcMessage>(wire.clone()).unwrap(),
            message,
            "{wire}"
        );
        assert_eq!(message.kind(), "DevSeed");
    }
}

#[cfg(debug_assertions)]
#[test]
fn dev_seed_without_yes_deserializes_as_not_confirmed() {
    let message: IpcMessage = serde_json::from_str(r#"{"type":"devSeed"}"#).unwrap();
    assert_eq!(message, IpcMessage::DevSeed { yes: false });
}

#[cfg(debug_assertions)]
#[test]
fn dev_snapshot_has_its_wire_shape_and_kind() {
    use std::path::PathBuf;

    for (window, wire) in [
        (
            None,
            serde_json::json!({ "type": "devSnapshot", "path": "/w/shot.png", "window": null }),
        ),
        (
            Some("settings".to_string()),
            serde_json::json!({ "type": "devSnapshot", "path": "/w/shot.png", "window": "settings" }),
        ),
    ] {
        let message = IpcMessage::DevSnapshot {
            path: PathBuf::from("/w/shot.png"),
            window,
        };
        assert_eq!(serde_json::to_value(&message).unwrap(), wire, "{wire}");
        assert_eq!(
            serde_json::from_value::<IpcMessage>(wire.clone()).unwrap(),
            message,
            "{wire}"
        );
        assert_eq!(message.kind(), "DevSnapshot");
    }
}

#[cfg(debug_assertions)]
#[test]
fn dev_snapshot_without_a_window_deserializes_as_the_main_window() {
    use std::path::PathBuf;

    let message: IpcMessage =
        serde_json::from_str(r#"{"type":"devSnapshot","path":"/w/shot.png"}"#).unwrap();
    assert_eq!(
        message,
        IpcMessage::DevSnapshot {
            path: PathBuf::from("/w/shot.png"),
            window: None
        }
    );
}

#[test]
fn activate_without_hidden_deserializes_as_not_hidden() {
    let message: IpcMessage = serde_json::from_str(r#"{"type":"activate"}"#).unwrap();
    assert_eq!(message, IpcMessage::Activate { hidden: false });
}

#[test]
fn message_kinds_name_the_type_without_its_contents() {
    for (message, kind) in [
        (IpcMessage::Activate { hidden: true }, "Activate"),
        (
            IpcMessage::Error {
                message: "secret".into(),
            },
            "Error",
        ),
        (IpcMessage::Show { focus: true }, "Show"),
        (IpcMessage::Quit, "Quit"),
        (IpcMessage::Status, "Status"),
    ] {
        assert_eq!(message.kind(), kind, "{message:?}");
    }
}

#[test]
fn only_launch_messages_are_launches() {
    use crate::store::ui::SidebarMode;
    use std::path::PathBuf;

    for (message, expected) in [
        (IpcMessage::Activate { hidden: true }, true),
        (IpcMessage::Activate { hidden: false }, true),
        (
            IpcMessage::Error {
                message: "boom".into(),
            },
            true,
        ),
        (IpcMessage::Show { focus: true }, true),
        (IpcMessage::Show { focus: false }, true),
        (
            IpcMessage::Open {
                project: None,
                profile: None,
            },
            false,
        ),
        (
            IpcMessage::List {
                mode: SidebarMode::Sources,
                filter: None,
            },
            false,
        ),
        (
            IpcMessage::Item {
                item_type: "skill".into(),
                name: "x".into(),
                edit: false,
            },
            false,
        ),
        (
            IpcMessage::File {
                path: PathBuf::from("/w/a.md"),
            },
            false,
        ),
        (IpcMessage::Status, false),
        (IpcMessage::Quit, false),
        (IpcMessage::Commands, false),
        (
            IpcMessage::RunCommand {
                id: "project:close".into(),
            },
            false,
        ),
    ] {
        assert_eq!(message.is_launch(), expected, "{message:?}");
    }
}

#[test]
fn ipc_error_from_an_app_error_keeps_its_kind_and_display_text() {
    let cases = [
        (
            AppError::InvalidField {
                field: "terminalApp".into(),
                message: "must not be empty".into(),
            },
            IpcError::new(ErrorKind::Invalid, "`terminalApp`: must not be empty"),
        ),
        (
            AppError::Io("denied".into()),
            IpcError::new(ErrorKind::Io, "File error: denied"),
        ),
        (
            AppError::NotFound("No such window".into()),
            IpcError::new(ErrorKind::NotFound, "No such window"),
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(IpcError::from(error.clone()), expected, "{error:?}");
    }
}
