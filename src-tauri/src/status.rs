//! Settings → Status: the facts about this build and where it keeps its files.

use std::path::Path;

use burrow_core::paths::tilde;
use burrow_core::status::CliLink as LinkState;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::settings::ResetFile;

/// Where `scripts/install.sh` links the `claude-manager` command.
const CLI_LINK: &str = ".local/bin/claude-manager";

/// Paths start with `~` for the home folder.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    /// `Claude Manager`, or `Claude Manager (Debug)` in debug builds.
    pub name: String,
    pub version: String,
    pub debug: bool,
    pub data_folder: String,
    pub log_folder: String,
    /// The socket the command line asks the running app through (ADR 0009).
    pub socket: String,
    pub command_line: CommandLine,
    /// The owner's files that were broken at launch and replaced by defaults.
    pub reset_at_launch: Vec<ResetFile>,
}

/// The `claude-manager` command on the PATH, at `path`.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct CommandLine {
    pub path: String,
    pub link: CliLink,
}

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum CliLink {
    /// Links to this app's binary.
    Installed,
    /// Missing, or links to something else.
    NotInstalled,
    /// Debug builds are never installed (ADR 0022).
    NotApplicable,
}

/// Whether `link` resolves to `exe`.
pub fn cli_link(link: &Path, exe: &Path, debug: bool) -> CliLink {
    if debug {
        return CliLink::NotApplicable;
    }
    match LinkState::of(link, exe) {
        LinkState::Installed => CliLink::Installed,
        LinkState::Missing | LinkState::Elsewhere(_) => CliLink::NotInstalled,
        LinkState::NotApplicable => CliLink::NotApplicable,
    }
}

/// The folders a status shows.
pub struct Folders<'a> {
    pub data: &'a Path,
    pub logs: &'a Path,
    pub socket: &'a Path,
}

/// The status of this build, from paths already read; without a home folder the command line shows where it
/// would be linked and counts as not installed.
pub fn build_status(
    home: Option<&Path>,
    exe: &Path,
    debug: bool,
    folders: Folders,
    reset_at_launch: Vec<ResetFile>,
) -> AppStatus {
    let command_line = match home {
        Some(home) => {
            let link = home.join(CLI_LINK);
            CommandLine {
                path: tilde(&link, Some(home)),
                link: cli_link(&link, exe, debug),
            }
        }
        None => CommandLine {
            path: format!("~/{CLI_LINK}"),
            link: if debug {
                CliLink::NotApplicable
            } else {
                CliLink::NotInstalled
            },
        },
    };
    AppStatus {
        name: crate::APP_NAME.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        debug,
        data_folder: tilde(folders.data, home),
        log_folder: tilde(folders.logs, home),
        socket: tilde(folders.socket, home),
        command_line,
        reset_at_launch,
    }
}

#[tauri::command]
pub fn app_status(app: AppHandle) -> AppResult<AppStatus> {
    let home = std::env::home_dir();
    let exe = std::env::current_exe()?;
    let data = crate::config_dir();
    let logs = app
        .path()
        .app_log_dir()
        .map_err(|e| AppError::Io(e.to_string()))?;
    let socket = crate::socket_path(&data);
    Ok(build_status(
        home.as_deref(),
        &exe,
        cfg!(debug_assertions),
        Folders {
            data: &data,
            logs: &logs,
            socket: &socket,
        },
        app.state::<AppState>().settings.reset_at_launch().to_vec(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folders<'a>(data: &'a Path, logs: &'a Path, socket: &'a Path) -> Folders<'a> {
        Folders { data, logs, socket }
    }

    #[test]
    fn a_link_to_this_binary_is_installed() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("claude-manager-bin");
        std::fs::write(&exe, "").unwrap();
        let link = dir.path().join("claude-manager");
        std::os::unix::fs::symlink(&exe, &link).unwrap();

        assert_eq!(cli_link(&link, &exe, false), CliLink::Installed);
    }

    #[test]
    fn a_missing_link_or_one_to_another_file_is_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("claude-manager-bin");
        let other = dir.path().join("other-bin");
        std::fs::write(&exe, "").unwrap();
        std::fs::write(&other, "").unwrap();
        let elsewhere = dir.path().join("elsewhere");
        std::os::unix::fs::symlink(&other, &elsewhere).unwrap();
        let dangling = dir.path().join("dangling");
        std::os::unix::fs::symlink(dir.path().join("gone"), &dangling).unwrap();

        for (link, name) in [
            (dir.path().join("missing"), "missing"),
            (elsewhere, "elsewhere"),
            (dangling, "dangling"),
        ] {
            assert_eq!(
                cli_link(&link, &exe, false),
                CliLink::NotInstalled,
                "{name}"
            );
        }
        assert_eq!(
            cli_link(&exe, &dir.path().join("no-such-exe"), false),
            CliLink::NotInstalled
        );
    }

    #[test]
    fn a_regular_file_where_the_link_should_be_is_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("claude-manager-bin");
        std::fs::write(&exe, "").unwrap();
        let link = dir.path().join("claude-manager");
        std::fs::write(&link, "").unwrap();

        assert_eq!(cli_link(&link, &exe, false), CliLink::NotInstalled);
    }

    #[test]
    fn debug_builds_never_report_an_installed_command_line() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("claude-manager-bin");
        std::fs::write(&exe, "").unwrap();
        let link = dir.path().join("claude-manager");
        std::os::unix::fs::symlink(&exe, &link).unwrap();

        assert_eq!(cli_link(&link, &exe, true), CliLink::NotApplicable);
        assert_eq!(
            cli_link(&dir.path().join("missing"), &exe, true),
            CliLink::NotApplicable
        );
    }

    #[test]
    fn the_status_shows_folders_with_tilde_and_the_command_line_link() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().canonicalize().unwrap();
        let exe = home.join("Applications/claude-manager-bin");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "").unwrap();
        let link = home.join(CLI_LINK);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&exe, &link).unwrap();
        let data = home.join("Library/Application Support/Claude Manager");
        let logs = home.join("Library/Logs/Claude Manager");
        let socket = data.join("app.sock");

        let status = build_status(
            Some(&home),
            &exe,
            false,
            folders(&data, &logs, &socket),
            Vec::new(),
        );

        assert_eq!(
            status,
            AppStatus {
                name: crate::APP_NAME.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                debug: false,
                data_folder: "~/Library/Application Support/Claude Manager".to_string(),
                log_folder: "~/Library/Logs/Claude Manager".to_string(),
                socket: "~/Library/Application Support/Claude Manager/app.sock".to_string(),
                command_line: CommandLine {
                    path: "~/.local/bin/claude-manager".to_string(),
                    link: CliLink::Installed,
                },
                reset_at_launch: Vec::new(),
            }
        );
    }

    #[test]
    fn a_debug_status_marks_the_command_line_not_applicable() {
        let home = tempfile::tempdir().unwrap();
        let exe = home.path().join("claude-manager-bin");
        let data = home.path().join("data");

        let status = build_status(
            Some(home.path()),
            &exe,
            true,
            folders(&data, &data, &data),
            Vec::new(),
        );

        assert!(status.debug);
        assert_eq!(status.command_line.link, CliLink::NotApplicable);
        assert_eq!(status.command_line.path, "~/.local/bin/claude-manager");
    }

    #[test]
    fn without_a_home_folder_paths_stay_absolute_and_the_command_line_is_not_installed() {
        let exe = PathBuf::from("/Applications/Claude Manager.app/Contents/MacOS/claude-manager");
        let data = PathBuf::from("/data");
        let logs = PathBuf::from("/logs");
        let socket = PathBuf::from("/data/app.sock");

        let release = build_status(
            None,
            &exe,
            false,
            folders(&data, &logs, &socket),
            Vec::new(),
        );
        let debug = build_status(None, &exe, true, folders(&data, &logs, &socket), Vec::new());

        assert_eq!(release.data_folder, "/data");
        assert_eq!(release.log_folder, "/logs");
        assert_eq!(release.socket, "/data/app.sock");
        assert_eq!(
            release.command_line,
            CommandLine {
                path: "~/.local/bin/claude-manager".to_string(),
                link: CliLink::NotInstalled,
            }
        );
        assert_eq!(debug.command_line.link, CliLink::NotApplicable);
    }

    #[test]
    fn the_status_serializes_with_camel_case_fields() {
        let status = AppStatus {
            name: "Claude Manager".into(),
            version: "1.2.3".into(),
            debug: false,
            data_folder: "~/data".into(),
            log_folder: "~/logs".into(),
            socket: "~/data/app.sock".into(),
            command_line: CommandLine {
                path: "~/.local/bin/claude-manager".into(),
                link: CliLink::NotApplicable,
            },
            reset_at_launch: vec![ResetFile {
                label: "Settings".into(),
                file: "settings.json".into(),
                kept_as: "settings.json.1.corrupt".into(),
            }],
        };

        assert_eq!(
            serde_json::to_value(&status).unwrap(),
            serde_json::json!({
                "name": "Claude Manager",
                "version": "1.2.3",
                "debug": false,
                "dataFolder": "~/data",
                "logFolder": "~/logs",
                "socket": "~/data/app.sock",
                "commandLine": {
                    "path": "~/.local/bin/claude-manager",
                    "link": "notApplicable",
                },
                "resetAtLaunch": [
                    {
                        "label": "Settings",
                        "file": "settings.json",
                        "keptAs": "settings.json.1.corrupt",
                    },
                ],
            })
        );
    }
}
