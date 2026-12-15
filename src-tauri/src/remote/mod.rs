//! Requests from other processes (the CLI, scripts/dev): `handle` maps each `IpcMessage` to the module that does it.
//! `places` moves the window (`open`, `item`, `file`), `views` answers the reading subcommands.

mod places;
mod views;

use std::time::Duration;

use serde::Serialize;
use tauri::AppHandle;

use crate::cli::reply::StatusReport;
use crate::cli::report::LaunchReport;
use crate::error::AppError;
use crate::ipc::{HandlerResult, IpcError, IpcMessage};
use crate::terminal::commands::launch_and_announce;
use crate::{bus, launch, menu, window};

/// Lets the reply to `quit` reach the sender before the app exits.
const QUIT_DELAY: Duration = Duration::from_millis(200);

/// Acknowledged; the sender prints nothing.
fn ack() -> HandlerResult {
    Ok(serde_json::Value::Null)
}

fn json(value: impl Serialize) -> HandlerResult {
    serde_json::to_value(value).map_err(|e| AppError::from(e).into())
}

fn quit_after_reply(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(QUIT_DELAY).await;
        app.exit(0);
    });
}

/// The app's side of Burrow's socket: every message goes to `handle`.
pub struct Remote(pub AppHandle);

impl burrow_core::ipc::Handler for Remote {
    type Message = IpcMessage;
    type Result = serde_json::Value;
    type Error = IpcError;

    fn kind(message: &IpcMessage) -> &'static str {
        message.kind()
    }

    fn handle(&self, message: IpcMessage) -> impl Future<Output = HandlerResult> + Send {
        handle(self.0.clone(), message)
    }

    fn malformed(&self) -> IpcError {
        IpcError::unknown_request()
    }
}

/// Handles one message from another process and returns what its sender prints.
pub async fn handle(app: AppHandle, message: IpcMessage) -> HandlerResult {
    log::info!("Received {} from another process", message.kind());
    crate::usage::record_cli(&app, message.kind());
    match message {
        IpcMessage::Show { focus } => {
            if focus {
                window::show_main(&app);
            } else {
                window::show_main_in_background(&app);
            }
            ack()
        }
        IpcMessage::Quit => {
            quit_after_reply(app);
            ack()
        }
        IpcMessage::Status => json(StatusReport {
            version: app.package_info().version.to_string(),
            window_visible: window::main_visible(&app),
        }),
        IpcMessage::Open { project, profile } => json(places::open(&app, project, profile).await?),
        IpcMessage::List { mode, filter } => json(views::list(app, mode, filter).await?),
        IpcMessage::Item {
            item_type,
            name,
            edit,
        } => json(places::item(app, item_type, name, edit).await?),
        IpcMessage::File { path } => json(places::file(app, path).await?),
        IpcMessage::Session => json(views::session(app).await?),
        IpcMessage::Environment => json(views::environment(app).await?),
        IpcMessage::Launch => json(LaunchReport {
            message: launch_and_announce(app).await?,
        }),
        IpcMessage::Commands => json(menu::catalog::catalog(&app)),
        IpcMessage::RunCommand { id } => {
            bus::app::run_command(app, id).await?;
            ack()
        }
        message @ (IpcMessage::Activate { .. } | IpcMessage::Error { .. }) => {
            launch::queue(&app, message);
            ack()
        }
        #[cfg(debug_assertions)]
        IpcMessage::Eval { js } => {
            crate::dev::eval(&app, &js);
            ack()
        }
        #[cfg(debug_assertions)]
        IpcMessage::DevSeed { yes } => json(crate::dev::seed(&app, yes)?),
        #[cfg(debug_assertions)]
        IpcMessage::DevSnapshot { path, window } => {
            json(crate::dev::snapshot::snapshot(&app, window, path).await?)
        }
    }
}
