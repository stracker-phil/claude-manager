//! Claude Manager's library: the modules and `run`, which reads the command line, hands off to a running
//! Claude Manager or starts the app.

mod app;
pub mod bus;
pub mod claude_paths;
pub mod cli;
mod commands;
pub mod connectors;
pub mod cost;
pub mod detail;
#[cfg(debug_assertions)]
mod dev;
pub mod edits;
pub mod environment;
pub mod error;
pub mod events;
mod folders;
mod handlers;
pub mod history;
mod instance;
pub mod ipc;
pub mod launch;
pub mod list;
pub use burrow_core::lock;
pub mod menu;
pub mod navigation;
pub mod overview;
pub mod preview;
mod remote;
pub mod scan;
pub mod sessions;
pub mod state;
pub mod status;
pub mod store;
pub mod terminal;
#[cfg(any(test, debug_assertions, feature = "test-util"))]
pub mod test_support;
pub mod window;

use std::path::{Path, PathBuf};

use crate::claude_paths::ClaudePaths;
use crate::cli::{CliOutcome, CliRequest, LogLevel};
use crate::ipc::IpcMessage;
use crate::state::{AppState, Sources};
use crate::store::create_private_dir;

/// The bundle identifier and config folder name; the debug build's own keeps its data apart (ADR 0022).
const IDENTIFIER: &str = if cfg!(debug_assertions) {
    "com.philippstracker.claude-manager.debug"
} else {
    "com.philippstracker.claude-manager"
};
pub const APP_NAME: &str = if cfg!(debug_assertions) {
    "Claude Manager (Debug)"
} else {
    "Claude Manager"
};
const SOCKET_NAME: &str = "claude-manager.sock";

/// Debug builds claim their own scheme (`tauri.debug.conf.json`), so links reach the installed app.
pub const LINK_SCHEME: &str = if cfg!(debug_assertions) {
    "claude-manager-debug"
} else {
    "claude-manager"
};

/// The socket the CLI asks the running app through, in `config_dir`.
pub(crate) fn socket_path(config_dir: &Path) -> PathBuf {
    config_dir.join(SOCKET_NAME)
}

fn home_dir() -> PathBuf {
    let Some(home) = std::env::home_dir() else {
        fail("Cannot locate the home directory for Claude Manager's settings");
    };
    home
}

/// Same directory Tauri resolves as `app_config_dir`, but available before the app starts.
pub(crate) fn config_dir() -> PathBuf {
    home_dir()
        .join("Library/Application Support")
        .join(IDENTIFIER)
}

/// Where the log plugin writes, as Tauri's `app_log_dir` names it on macOS.
pub fn log_dir() -> PathBuf {
    home_dir().join("Library/Logs").join(IDENTIFIER)
}

/// The real terminal launcher; its scripts wait in a private folder in the temporary directory.
fn system_terminal(home: &Path) -> terminal::SystemTerminal {
    let scripts = std::env::temp_dir().join(IDENTIFIER).join("launch");
    terminal::SystemTerminal::new(home, &scripts)
}

/// The real Claude Code files, `claude` and terminal (ADR 0022).
#[cfg(not(debug_assertions))]
fn sources(config_dir: &Path, home: &Path) -> Sources {
    Sources {
        claude: ClaudePaths::for_build(config_dir, home, false),
        mcp: Box::new(claude_cli(home)),
        terminal: Box::new(system_terminal(home)),
    }
}

/// The real `claude mcp list`, which starts looking for `claude` through a login shell when it isn't in a fixed
/// place.
fn claude_cli(home: &Path) -> connectors::ClaudeCli {
    let cli = connectors::ClaudeCli::new(home);
    cli.look_up();
    cli
}

/// The demo world, the stand-in `claude mcp list` and the recording launcher, unless
/// `CLAUDE_MANAGER_REAL_CLAUDE=1` (real files, read-only, and the real `claude`) or `CLAUDE_MANAGER_REAL_LAUNCH=1`.
#[cfg(debug_assertions)]
fn sources(config_dir: &Path, home: &Path) -> Sources {
    use crate::test_support::fakes;
    let real_claude = dev::real_claude();
    let mcp: Box<dyn connectors::McpList> = if real_claude {
        Box::new(claude_cli(home))
    } else if let Some(delay) = dev::stand_in_mcp_delay() {
        Box::new(fakes::SlowStandInMcpList { delay })
    } else {
        Box::new(fakes::StandInMcpList)
    };
    let terminal: Box<dyn terminal::TerminalLauncher> = if dev::real_launch() {
        Box::new(system_terminal(home))
    } else {
        Box::new(fakes::RecordingLauncher::to_file(
            &config_dir.join(fakes::LAUNCHES_FILE),
        ))
    };
    Sources {
        claude: ClaudePaths::for_build(config_dir, home, real_claude),
        mcp,
        terminal,
    }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}

/// What this launch starts the app with; exits instead when the command line is answered without starting it.
fn dispatch(socket: &Path) -> (IpcMessage, Option<LogLevel>, bool) {
    match cli::parse(std::env::args_os()) {
        CliOutcome::Exit { message, code } => {
            if code == 0 {
                print!("{message}");
            } else {
                eprint!("{message}");
            }
            std::process::exit(code);
        }
        CliOutcome::Run { hidden, log_level } => {
            (IpcMessage::Activate { hidden }, log_level, hidden)
        }
        CliOutcome::Ask(CliRequest { message, json }) => {
            let Some(code) = instance::ask(socket, &message, json) else {
                fail("Claude Manager isn't running")
            };
            std::process::exit(code);
        }
        CliOutcome::Remote(CliRequest { message, json }) => {
            if let Some(code) = instance::ask(socket, &message, json) {
                std::process::exit(code);
            }
            (message, None, false)
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config_dir = config_dir();
    if let Err(e) = create_private_dir(&config_dir) {
        eprintln!("Cannot create {}: {e}", config_dir.display());
    }
    let socket = socket_path(&config_dir);

    let (message, log_level, hidden) = dispatch(&socket);
    let _instance_lock = instance::forward_or_lock(&config_dir, &socket, &message);
    // Before the log plugin creates it with default modes.
    if let Err(e) = create_private_dir(&log_dir()) {
        eprintln!("Cannot create {}: {e}", log_dir().display());
    }
    #[cfg(debug_assertions)]
    if !dev::real_claude() {
        test_support::demo::seed_first_run(&config_dir);
    }
    let state = AppState::open(&config_dir, sources(&config_dir, &home_dir()));
    app::start(
        state,
        socket,
        message,
        log_level.unwrap_or_default(),
        hidden,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    const NETWORK_CRATES: &[&str] = &[
        "reqwest",
        "hyper",
        "ureq",
        "isahc",
        "surf",
        "attohttpc",
        "tiny_http",
        "axum",
        "actix-web",
        "warp",
        "tauri-plugin-http",
        "tauri-plugin-updater",
    ];

    fn configs() -> (serde_json::Value, serde_json::Value) {
        let release = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let debug = serde_json::from_str(include_str!("../tauri.debug.conf.json")).unwrap();
        (release, debug)
    }

    fn this_build() -> serde_json::Value {
        let (release, debug) = configs();
        if cfg!(debug_assertions) {
            debug
        } else {
            release
        }
    }

    #[test]
    fn identifier_matches_the_tauri_config() {
        assert_eq!(this_build()["identifier"], serde_json::json!(IDENTIFIER));
    }

    #[test]
    fn log_dir_is_the_library_logs_folder_of_this_builds_identifier() {
        let identifier = this_build()["identifier"].as_str().unwrap().to_string();

        assert!(
            log_dir().ends_with(Path::new("Library/Logs").join(identifier)),
            "{:?}",
            log_dir()
        );
    }

    #[test]
    fn app_name_matches_the_product_name_in_the_tauri_config() {
        assert_eq!(this_build()["productName"], serde_json::json!(APP_NAME));
    }

    #[test]
    fn link_scheme_matches_the_deep_link_scheme_in_the_tauri_config() {
        assert_eq!(
            this_build()["plugins"]["deep-link"]["desktop"]["schemes"],
            serde_json::json!([LINK_SCHEME])
        );
    }

    #[test]
    fn the_debug_build_differs_from_the_release_build_in_name_identifier_and_scheme() {
        let (release, debug) = configs();
        assert_eq!(release["productName"], "Claude Manager");
        assert_eq!(debug["productName"], "Claude Manager (Debug)");
        assert_eq!(
            debug["identifier"],
            serde_json::json!(format!("{}.debug", release["identifier"].as_str().unwrap()))
        );
        let schemes = |config: &serde_json::Value| {
            config["plugins"]["deep-link"]["desktop"]["schemes"].clone()
        };
        assert_eq!(schemes(&release), serde_json::json!(["claude-manager"]));
        assert_eq!(schemes(&debug), serde_json::json!(["claude-manager-debug"]));
    }

    #[test]
    fn version_is_the_same_in_cargo_tauri_config_and_package_json() {
        let (release, _) = configs();
        let package: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../package.json"))
                .unwrap(),
        )
        .unwrap();
        let cargo = env!("CARGO_PKG_VERSION");

        assert_eq!(
            release["version"],
            serde_json::json!(cargo),
            "tauri.conf.json"
        );
        assert_eq!(package["version"], serde_json::json!(cargo), "package.json");
        let parts: Vec<&str> = cargo.split('.').collect();
        assert!(
            parts.len() == 3
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit())),
            "{cargo}"
        );
    }

    #[test]
    fn no_network_crate_is_compiled_for_macos() {
        let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let output = Command::new(env!("CARGO"))
            .args(["tree", "--offline", "--manifest-path", manifest])
            .args([
                "-e",
                "normal",
                "--target",
                "aarch64-apple-darwin",
                "--prefix",
                "none",
            ])
            .output()
            .expect("run cargo tree");
        assert!(
            output.status.success(),
            "cargo tree failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let tree = String::from_utf8(output.stdout).unwrap();
        for line in tree.lines() {
            let name = line.split_whitespace().next().unwrap_or_default();
            assert!(
                !NETWORK_CRATES.contains(&name),
                "network crate `{name}` is compiled for macOS (ADR 0016): {line}"
            );
        }
    }

    #[test]
    fn cargo_manifest_names_no_network_crate() {
        let manifest = include_str!("../Cargo.toml");
        for line in manifest.lines() {
            let name = line
                .split(['=', ' '])
                .next()
                .unwrap_or_default()
                .trim()
                .trim_matches('"');
            assert!(
                !NETWORK_CRATES.contains(&name),
                "Cargo.toml depends on `{name}` (ADR 0016)"
            );
        }
    }
}
