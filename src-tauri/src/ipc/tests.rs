use std::io::{self, BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use super::*;
use crate::error::{AppError, ErrorKind};
use crate::test_support::temp_config_dir;

fn serve_into_channel(socket: &Path) -> mpsc::UnboundedReceiver<IpcMessage> {
    let (tx, rx) = mpsc::unbounded_channel();
    let listener = bind(socket).unwrap();
    tokio::spawn(serve(listener, move |m| {
        let _ = tx.send(m);
        async { Ok(serde_json::Value::Null) }
    }));
    rx
}

fn serve_answering(socket: &Path) {
    let listener = bind(socket).unwrap();
    tokio::spawn(serve(listener, |m| async move {
        match m {
            IpcMessage::Error { message } => Err(IpcError::new(
                ErrorKind::Invalid,
                format!("failed: {message}"),
            )),
            other => Ok(serde_json::json!({ "handled": other.kind() })),
        }
    }));
}

async fn ask(socket: &Path, message: IpcMessage) -> io::Result<Option<IpcReply>> {
    let socket = socket.to_path_buf();
    tokio::task::spawn_blocking(move || request(&socket, message))
        .await
        .unwrap()
}

async fn forward(socket: &Path, message: IpcMessage) -> Forward {
    let socket = socket.to_path_buf();
    tokio::task::spawn_blocking(move || try_forward(&socket, &message))
        .await
        .unwrap()
        .unwrap()
}

/// Sends raw bytes and returns whatever the server answers before closing.
async fn raw_exchange(socket: &Path, bytes: &[u8]) -> String {
    let mut stream = tokio::net::UnixStream::connect(socket).await.unwrap();
    let _ = stream.write_all(bytes).await;
    let mut reply = String::new();
    let _ = stream.read_to_string(&mut reply).await;
    reply
}

fn activate() -> IpcMessage {
    IpcMessage::Activate { hidden: false }
}

#[tokio::test]
async fn successful_request_is_answered_with_the_handler_result_under_its_id() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    serve_answering(&socket);

    let reply = ask(&socket, activate()).await.unwrap().unwrap();

    assert!(reply.ok);
    assert_eq!(reply.result, serde_json::json!({ "handled": "Activate" }));
    assert_eq!(reply.error, None);
    assert!(!reply.id.is_empty());
}

#[tokio::test]
async fn failing_request_is_answered_with_the_handler_error() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    serve_answering(&socket);

    let reply = ask(
        &socket,
        IpcMessage::Error {
            message: "x".into(),
        },
    )
    .await
    .unwrap()
    .unwrap();

    assert!(!reply.ok);
    assert_eq!(reply.result, serde_json::Value::Null);
    let expected = IpcError::new(ErrorKind::Invalid, "failed: x");
    assert_eq!(reply.error, Some(expected.clone()));
    assert_eq!(reply.into_result(), Err(expected));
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
fn replies_carry_the_error_kind_and_message_on_the_wire() {
    let reply = IpcReply {
        id: "7".into(),
        ok: false,
        result: serde_json::Value::Null,
        error: Some(IpcError::new(ErrorKind::NotFound, "No such window")),
    };
    assert_eq!(
        serde_json::to_value(&reply).unwrap(),
        serde_json::json!({
            "id": "7",
            "ok": false,
            "result": null,
            "error": { "kind": "not_found", "message": "No such window" }
        })
    );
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

#[test]
fn a_failed_reply_without_an_error_gets_a_generic_message() {
    let reply = IpcReply {
        id: "1".into(),
        ok: false,
        result: serde_json::Value::Null,
        error: None,
    };
    assert_eq!(
        reply.into_result(),
        Err(IpcError::new(ErrorKind::Io, "The request failed"))
    );
}

#[test]
fn a_successful_reply_turns_into_its_result() {
    let reply = IpcReply {
        id: "1".into(),
        ok: true,
        result: serde_json::json!({ "ids": [1, 2] }),
        error: None,
    };
    assert_eq!(
        reply.into_result(),
        Ok(serde_json::json!({ "ids": [1, 2] }))
    );
}

#[tokio::test]
async fn request_over_64_kib_gets_no_reply_and_returns_an_error() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let mut rx = serve_into_channel(&socket);

    let huge = IpcMessage::Error {
        message: "a".repeat(MAX_MESSAGE_BYTES as usize + 1),
    };
    assert!(ask(&socket, huge).await.is_err());

    assert_eq!(forward(&socket, activate()).await, Forward::Delivered);
    assert_eq!(rx.recv().await.unwrap(), activate());
}

#[tokio::test]
async fn one_way_message_is_acknowledged_with_ok_and_reaches_the_handler() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let mut rx = serve_into_channel(&socket);

    let line = format!("{}\n", serde_json::to_string(&activate()).unwrap());
    assert_eq!(raw_exchange(&socket, line.as_bytes()).await, "ok\n");
    assert_eq!(rx.recv().await.unwrap(), activate());

    assert_eq!(forward(&socket, activate()).await, Forward::Delivered);
    assert_eq!(rx.recv().await.unwrap(), activate());
}

#[tokio::test]
async fn one_way_message_is_acknowledged_even_when_the_handler_fails() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    serve_answering(&socket);

    let failing = IpcMessage::Error {
        message: "x".into(),
    };
    assert_eq!(forward(&socket, failing).await, Forward::Delivered);
}

#[tokio::test]
async fn messages_round_trip_through_the_socket() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let mut rx = serve_into_channel(&socket);

    for message in [
        IpcMessage::Error {
            message: "boom".into(),
        },
        IpcMessage::Show { focus: true },
        IpcMessage::Show { focus: false },
        IpcMessage::Activate { hidden: true },
        IpcMessage::Status,
        IpcMessage::Quit,
        activate(),
    ] {
        assert_eq!(forward(&socket, message.clone()).await, Forward::Delivered);
        assert_eq!(rx.recv().await.unwrap(), message);
    }
}

#[tokio::test]
async fn malformed_line_gets_no_ack_and_reaches_no_handler() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let mut rx = serve_into_channel(&socket);

    assert_eq!(raw_exchange(&socket, b"{\"type\": nope\n").await, "");

    assert_eq!(forward(&socket, activate()).await, Forward::Delivered);
    assert_eq!(rx.recv().await.unwrap(), activate());
}

#[tokio::test]
async fn line_over_64_kib_is_refused() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let mut rx = serve_into_channel(&socket);

    let mut huge = br#"{"type":"error","message":""#.to_vec();
    huge.extend(std::iter::repeat_n(b'a', 70 * 1024));
    huge.extend_from_slice(b"\"}\n");
    assert_eq!(raw_exchange(&socket, &huge).await, "");

    assert_eq!(forward(&socket, activate()).await, Forward::Delivered);
    assert_eq!(rx.recv().await.unwrap(), activate());
}

#[tokio::test]
async fn two_clients_at_once_are_both_served() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let mut rx = serve_into_channel(&socket);

    let first = IpcMessage::Error {
        message: "first".into(),
    };
    let second = IpcMessage::Error {
        message: "second".into(),
    };
    let (a, b) = tokio::join!(
        forward(&socket, first.clone()),
        forward(&socket, second.clone())
    );
    assert_eq!((a, b), (Forward::Delivered, Forward::Delivered));

    let mut received = vec![rx.recv().await.unwrap(), rx.recv().await.unwrap()];
    received.sort_by_key(|m| format!("{m:?}"));
    assert_eq!(received, vec![first, second]);
}

#[test]
fn forwarding_without_running_instance_reports_no_instance() {
    let dir = temp_config_dir();
    let forwarded = try_forward(&dir.path().join("none.sock"), &activate()).unwrap();
    assert_eq!(forwarded, Forward::NoInstance);
}

#[test]
fn request_without_a_socket_returns_none() {
    let dir = temp_config_dir();
    let reply = request(&dir.path().join("none.sock"), activate()).unwrap();
    assert_eq!(reply, None);
}

#[test]
fn stale_socket_file_means_no_instance_and_is_replaced_by_bind() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    drop(UnixListener::bind(&socket).unwrap());
    assert!(socket.exists());

    assert_eq!(
        try_forward(&socket, &activate()).unwrap(),
        Forward::NoInstance
    );
    assert!(bind(&socket).is_ok());
}

#[test]
fn bind_refuses_while_a_listener_is_alive() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let _alive = bind(&socket).unwrap();
    let err = bind(&socket).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::AddrInUse);
}

#[test]
fn instance_that_closes_without_ack_rejects_the_message() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
    });

    let forwarded = try_forward(&socket, &activate()).unwrap();
    server.join().unwrap();
    assert_eq!(forwarded, Forward::Rejected);
}

#[test]
fn socket_is_private_to_the_user() {
    let dir = temp_config_dir();
    let socket = dir.path().join("claude-manager.sock");
    let _listener = bind(&socket).unwrap();
    let mode = std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[tokio::test]
async fn a_connection_past_the_cap_is_closed_at_once_and_service_resumes_when_others_leave() {
    // Mirrors the private `MAX_CONNECTIONS` in `server.rs`.
    const CAP: usize = 32;
    let dir = temp_config_dir();
    let socket = dir.path().join("cm.sock");
    serve_answering(&socket);

    let mut idle = Vec::new();
    for _ in 0..CAP {
        idle.push(tokio::net::UnixStream::connect(&socket).await.unwrap());
    }

    let mut extra = tokio::net::UnixStream::connect(&socket).await.unwrap();
    let mut buf = [0u8; 16];
    let read = tokio::time::timeout(Duration::from_secs(2), extra.read(&mut buf)).await;
    assert!(
        matches!(read, Ok(Ok(0))),
        "expected EOF on the extra connection, got {read:?}"
    );

    drop(idle);
    drop(extra);

    let answered = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Ok(Some(reply)) = ask(&socket, activate()).await {
                return reply;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("no reply after the idle connections were dropped");
    assert_eq!(
        answered.into_result(),
        Ok(serde_json::json!({ "handled": "Activate" }))
    );
}
