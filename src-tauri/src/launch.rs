//! What a launch leaves for the page: queued until the page listens.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::events::LAUNCH_EVENT;
use crate::ipc::IpcMessage;
use crate::lock::MutexExt;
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

/// `LaunchEvent`s waiting for the page to take them (`take_launch_events`).
#[derive(Default)]
pub struct LaunchQueue {
    events: Mutex<Vec<LaunchEvent>>,
}

impl LaunchQueue {
    /// Returns true when the message produced an event for the page.
    pub fn push(&self, message: IpcMessage) -> bool {
        if !message.is_launch() {
            return false;
        }
        let event = match message {
            IpcMessage::Error { message } => LaunchEvent::Error { message },
            IpcMessage::Activate { hidden: true } => return false,
            _ => LaunchEvent::Activate,
        };
        self.push_event(event);
        true
    }

    pub fn push_event(&self, event: LaunchEvent) {
        self.events.lock_unpoisoned().push(event);
    }

    pub fn take_events(&self) -> Vec<LaunchEvent> {
        std::mem::take(&mut *self.events.lock_unpoisoned())
    }
}

/// Also shows the window, except for a hidden activation.
pub fn queue(handle: &AppHandle, message: IpcMessage) {
    let show = !matches!(message, IpcMessage::Activate { hidden: true });
    if handle.state::<AppState>().launches.push(message) {
        notify(handle);
    }
    if show {
        window::show_main(handle);
    }
}

/// Leaves `event` for the page and brings the window to the front.
pub fn deliver(handle: &AppHandle, event: LaunchEvent) {
    handle.state::<AppState>().launches.push_event(event);
    notify(handle);
    window::show_main(handle);
}

fn notify(handle: &AppHandle) {
    if let Err(e) = handle.emit(LAUNCH_EVENT, ()) {
        log::warn!("Couldn't notify the page of a launch: {e}");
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
    fn events_come_out_in_the_order_they_were_pushed() {
        let queue = LaunchQueue::default();
        queue.push(error("first"));
        queue.push(IpcMessage::Show { focus: false });
        queue.push(error("second"));

        assert_eq!(
            queue.take_events(),
            vec![
                LaunchEvent::Error {
                    message: "first".into()
                },
                LaunchEvent::Activate,
                LaunchEvent::Error {
                    message: "second".into()
                },
            ]
        );
    }

    #[test]
    fn events_are_taken_only_once() {
        let queue = LaunchQueue::default();
        queue.push(IpcMessage::Activate { hidden: false });

        assert_eq!(queue.take_events(), vec![LaunchEvent::Activate]);
        assert_eq!(queue.take_events(), vec![]);
    }

    #[test]
    fn an_empty_queue_yields_no_events() {
        assert_eq!(LaunchQueue::default().take_events(), vec![]);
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
            let queue = LaunchQueue::default();
            assert!(queue.push(message.clone()), "{message:?}");
            assert_eq!(queue.take_events(), vec![expected], "{message:?}");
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
            let queue = LaunchQueue::default();
            assert!(!queue.push(message.clone()), "{message:?}");
            assert_eq!(queue.take_events(), vec![], "{message:?}");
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
    fn pushed_events_queue_in_order_with_those_from_messages() {
        let queue = LaunchQueue::default();
        queue.push(error("first"));
        queue.push_event(select(None, false));
        queue.push(IpcMessage::Show { focus: true });
        queue.push_event(select(Some(SidebarMode::Files), true));

        assert_eq!(
            queue.take_events(),
            vec![
                LaunchEvent::Error {
                    message: "first".into()
                },
                select(None, false),
                LaunchEvent::Activate,
                select(Some(SidebarMode::Files), true),
            ]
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
            let queue = LaunchQueue::default();
            assert!(!queue.push(message.clone()), "{message:?}");
            assert_eq!(queue.take_events(), vec![], "{message:?}");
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
