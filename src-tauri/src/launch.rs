//! What a launch or the command line asks of the page, held in Burrow's `LaunchQueue` until the page listens.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::events::LAUNCH_EVENT;
use crate::ipc::IpcMessage;
use crate::navigation::RowTarget;
use crate::state::AppState;
use crate::store::ui::SidebarMode;
use crate::window;

/// Something the page acts on once it listens: from the launch that started the app or a later one.
#[derive(Serialize, Debug, Clone, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LaunchEvent {
    Error {
        message: String,
    },
    Activate,
    /// Select `target` as Go To does (`claude-manager item`, `file`): in `mode` when set, else in the mode shown;
    /// `edit` then opens the editor on it.
    Select {
        target: RowTarget,
        mode: Option<SidebarMode>,
        edit: bool,
    },
}

impl LaunchEvent {
    /// What a launch message asks of the page; `None` for a hidden activation and the CLI's requests.
    pub fn from_message(message: IpcMessage) -> Option<Self> {
        match message {
            IpcMessage::Error { message } => Some(Self::Error { message }),
            IpcMessage::Activate { hidden: false } | IpcMessage::Show { .. } => {
                Some(Self::Activate)
            }
            _ => None,
        }
    }
}

pub type LaunchQueue = burrow_core::launch::LaunchQueue<LaunchEvent>;

/// Hands the page what `message` asks and shows the window, except for a hidden activation.
pub fn queue(handle: &AppHandle, message: IpcMessage) {
    let show = !matches!(message, IpcMessage::Activate { hidden: true });
    if let Some(event) = LaunchEvent::from_message(message) {
        send(handle, event);
    }
    if show {
        window::show_main(handle);
    }
}

/// Hands the page `event` and brings the window to the front.
pub fn queue_event(handle: &AppHandle, event: LaunchEvent) {
    send(handle, event);
    window::show_main(handle);
}

/// Hands the page `event` without touching the window.
pub fn send(handle: &AppHandle, event: LaunchEvent) {
    launches(handle).send(event, |event| deliver(handle, event));
}

/// The page listens: what was held reaches it in order.
pub fn listen(handle: &AppHandle) {
    launches(handle).listen(|event| deliver(handle, event));
}

/// The page is loading again: events wait for its next `listen`.
pub fn hold(handle: &AppHandle) {
    launches(handle).hold();
}

fn launches(handle: &AppHandle) -> &LaunchQueue {
    &handle.state::<AppState>().inner().launches
}

fn deliver(handle: &AppHandle, event: LaunchEvent) {
    if let Err(e) = handle.emit_to(window::MAIN, LAUNCH_EVENT, event) {
        log::warn!("Couldn't hand the page a launch event: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(message: &str) -> IpcMessage {
        IpcMessage::Error {
            message: message.into(),
        }
    }

    #[test]
    fn messages_that_reach_the_page_produce_an_event() {
        for (message, expected) in [
            (
                IpcMessage::Activate { hidden: false },
                LaunchEvent::Activate,
            ),
            (IpcMessage::Show { focus: false }, LaunchEvent::Activate),
            (IpcMessage::Show { focus: true }, LaunchEvent::Activate),
            (
                error("boom"),
                LaunchEvent::Error {
                    message: "boom".into(),
                },
            ),
        ] {
            assert_eq!(
                LaunchEvent::from_message(message.clone()),
                Some(expected),
                "{message:?}"
            );
        }
    }

    #[test]
    fn messages_for_the_app_alone_produce_no_event() {
        let mut messages = vec![
            IpcMessage::Activate { hidden: true },
            IpcMessage::Quit,
            IpcMessage::Status,
        ];
        #[cfg(debug_assertions)]
        messages.push(IpcMessage::Eval { js: "1 + 1".into() });
        for message in messages {
            assert_eq!(
                LaunchEvent::from_message(message.clone()),
                None,
                "{message:?}"
            );
        }
    }

    fn select(mode: Option<SidebarMode>, edit: bool) -> LaunchEvent {
        LaunchEvent::Select {
            target: RowTarget {
                id: "user/skill/release-notes".into(),
                places: crate::list::Places {
                    sources: Some("user".into()),
                    types: Some("skill".into()),
                    files: Some("user".into()),
                    item: Some("user/skill/release-notes".into()),
                    file: Some("file:/w/home/.claude/skills/release-notes/SKILL.md".into()),
                },
                every_session: true,
            },
            mode,
            edit,
        }
    }

    #[test]
    fn a_select_event_serializes_its_target_mode_and_edit_flag() {
        let target = serde_json::json!({
            "id": "user/skill/release-notes",
            "places": {
                "sources": "user",
                "types": "skill",
                "files": "user",
                "item": "user/skill/release-notes",
                "file": "file:/w/home/.claude/skills/release-notes/SKILL.md",
            },
            "everySession": true,
        });

        assert_eq!(
            serde_json::to_value(select(Some(SidebarMode::Files), false)).unwrap(),
            serde_json::json!({ "type": "select", "target": target, "mode": "files", "edit": false })
        );
        assert_eq!(
            serde_json::to_value(select(None, true)).unwrap(),
            serde_json::json!({ "type": "select", "target": target, "mode": null, "edit": true })
        );
    }

    #[test]
    fn command_line_messages_leave_no_event_of_their_own() {
        for message in [
            IpcMessage::Open {
                project: None,
                profile: None,
            },
            IpcMessage::List {
                mode: SidebarMode::Types,
                filter: None,
            },
            IpcMessage::Item {
                item_type: "skill".into(),
                name: "x".into(),
                edit: false,
            },
            IpcMessage::File {
                path: "/w/a.md".into(),
            },
            IpcMessage::Session,
            IpcMessage::Environment,
            IpcMessage::Launch,
        ] {
            assert_eq!(
                LaunchEvent::from_message(message.clone()),
                None,
                "{message:?}"
            );
        }
    }

    #[test]
    fn events_serialize_with_a_type_tag() {
        assert_eq!(
            serde_json::to_value(LaunchEvent::Activate).unwrap(),
            serde_json::json!({ "type": "activate" })
        );
        assert_eq!(
            serde_json::to_value(LaunchEvent::Error {
                message: "boom".into()
            })
            .unwrap(),
            serde_json::json!({ "type": "error", "message": "boom" })
        );
    }
}
