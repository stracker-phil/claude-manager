//! The Tauri app: managed state, plugins, window and menu events, setup and the run loop.

use std::io;
use std::os::unix::net::UnixListener;
use std::path::Path;

use burrow_core::instance::InstanceLock;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;

use crate::cli::LogLevel;
use crate::handlers::handlers;
use crate::ipc::{IpcMessage, TIMEOUT};
use crate::launch::LaunchEvent;
use crate::state::AppState;
use crate::usage::{self, LaunchHow, UsageEvent, Via, WindowAction};
use crate::{bus, environment, menu, remote, window};

pub fn start(
    open_state: impl FnOnce() -> AppState + Send + 'static,
    socket: &Path,
    instance_lock: &InstanceLock,
    initial: IpcMessage,
    log_level: LogLevel,
    hidden: bool,
) {
    // Bound before the app is built, so a client connecting meanwhile waits instead of finding no instance.
    let listener = burrow_core::ipc::bind(socket, instance_lock);
    tauri::Builder::default()
        .manage(commands_bus())
        .manage(burrow_tauri::menu::MenuBar::new())
        .manage(menu::MenuLists::default())
        .plugin(burrow_tauri::log::private_log_dir())
        .plugin(burrow_tauri::log::log_plugin())
        .plugin(burrow_tauri::log::init_logging(log_level.into()))
        // State opens once the logger runs, so a store file moved aside at launch leaves its warning in the log.
        .plugin(burrow_tauri::log::after_logging(move |app| {
            let state = open_state();
            let record_usage = state.settings.get().record_usage;
            app.manage(state);
            usage::manage(app, record_usage);
            Ok(())
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(burrow_tauri::navigation::guard())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started && webview.label() == window::MAIN {
                crate::launch::hold(webview.app_handle());
            }
        })
        .on_menu_event(|app, event| menu::clicked(app, event.id().as_ref()))
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(true) = event {
                usage::record_window(window.app_handle(), window.label(), WindowAction::Focus);
            }
            if let WindowEvent::CloseRequested { api, .. } = event
                && window::close_requested(window.app_handle(), window.label())
            {
                api.prevent_close();
            }
        })
        .setup(move |app| {
            log::info!("Claude Manager {} started", env!("CARGO_PKG_VERSION"));
            let how = launch_how(&initial, hidden);
            usage::record(app.handle(), UsageEvent::Launch { how });
            menu::refresh(app.handle());
            environment::lifecycle::start(app.handle());
            take_initial(app.handle(), initial);
            #[cfg(debug_assertions)]
            apply_dev_frame(app);
            serve_ipc(app.handle().clone(), listener);
            listen_for_links(app.handle());
            // The window starts invisible (tauri.conf.json), so a hidden start never flashes it.
            if !hidden {
                window::show_main(app.handle());
            }
            Ok(())
        })
        .invoke_handler(handlers())
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // Hiding the last window must not end the app; only Quit does (with an exit code).
            RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            RunEvent::Reopen { .. } => window::show_main(app),
            RunEvent::Exit => {
                usage::record(app, UsageEvent::Quit);
                usage::close(app);
            }
            _ => {}
        });
}

/// How the app was started: by the CLI with a request, hidden at login, or from the Dock or Finder.
fn launch_how(initial: &IpcMessage, hidden: bool) -> LaunchHow {
    if !initial.is_launch() {
        LaunchHow::Cli
    } else if hidden {
        LaunchHow::Login
    } else {
        LaunchHow::Dock
    }
}

/// A launch for the page waits for it; a request that started the app (`claude-manager open`) runs now, and its
/// failure shows in the window, as no terminal waits for the answer.
fn take_initial(app: &AppHandle, initial: IpcMessage) {
    if initial.is_launch() {
        if let Some(event) = LaunchEvent::from_message(initial) {
            crate::launch::send(app, event);
        }
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = remote::handle(app.clone(), initial).await {
            crate::launch::queue(&app, IpcMessage::Error { message: e.message });
        }
    });
}

fn commands_bus() -> bus::Bus {
    let mut commands = bus::new();
    bus::register(&mut commands);
    commands
}

/// Links (`claude-manager://…`) bring the window forward.
fn listen_for_links(app: &AppHandle) {
    let handle = app.clone();
    app.deep_link().on_open_url(move |_| {
        log::info!("Opened by a link");
        let id = "app:show".to_string();
        usage::record(&handle, UsageEvent::Command { id, via: Via::Link });
        window::show_main(&handle);
    });
}

#[cfg(debug_assertions)]
fn apply_dev_frame(app: &tauri::App) {
    let Some(window) = app.get_webview_window(window::MAIN) else {
        return;
    };
    crate::dev::snapshot::keep_painting(&window);
    crate::dev::apply_window_frame(&window);
}

/// Without the socket the app still runs, only without single-instance handoff.
fn serve_ipc(handle: AppHandle, listener: io::Result<UnixListener>) {
    match listener {
        Ok(listener) => {
            tauri::async_runtime::spawn(burrow_core::ipc::serve(
                listener,
                remote::Remote(handle),
                TIMEOUT,
            ));
        }
        Err(e) => log::warn!("Cannot listen on the IPC socket: {:?}", e.kind()),
    }
}
