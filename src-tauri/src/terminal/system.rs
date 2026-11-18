//! The real launcher: writes the `.command` script into a private folder and opens it with the chosen terminal
//! app through `open`. Running a local program is no network code (ADR 0016).

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use super::script::{is_inherited, session_script};
use super::{LaunchRequest, TerminalApp, TerminalLauncher};
use crate::connectors::{CLAUDE_MISSING, find_claude, require_claude};
use crate::error::{AppError, AppResult};
use crate::store::create_private_dir;

const OPEN: &str = "/usr/bin/open";
/// A script the terminal never ran (it didn't start) is deleted when the next one is written after this.
const KEEP_SCRIPTS: Duration = Duration::from_secs(60 * 60);
/// How many names a script tries before giving up when each is taken.
const NAME_ATTEMPTS: u32 = 8;

/// The arguments for `open` that start `script` in `app`. Ghostty runs a command given with `-e`; the others
/// open `.command` files as Terminal does.
fn open_args(app: TerminalApp, script: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = match app {
        TerminalApp::Ghostty => vec![
            "-na".into(),
            app.name().into(),
            "--args".into(),
            "-e".into(),
        ],
        _ => vec!["-a".into(), app.name().into()],
    };
    args.push(script.as_os_str().to_owned());
    args
}

/// `open` starting `script` in `terminal`, without what a parent Claude session passed down.
fn open_command(terminal: TerminalApp, script: &Path) -> Command {
    let mut open = Command::new(OPEN);
    open.args(open_args(terminal, script));
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(is_inherited) {
            open.env_remove(name);
        }
    }
    open
}

/// Starts sessions in a real terminal app.
pub struct SystemTerminal {
    home: PathBuf,
    /// Holds the scripts until they delete themselves; private to the owner.
    scripts: PathBuf,
}

impl SystemTerminal {
    pub fn new(home: &Path, scripts: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            scripts: scripts.to_path_buf(),
        }
    }

    /// Writes the script for `request` with `claude`, readable and runnable by the owner only.
    fn write_script(&self, request: &LaunchRequest, claude: &Path) -> AppResult<PathBuf> {
        let dir = request.project.as_deref().unwrap_or(&self.home);
        if !dir.is_dir() {
            return Err(AppError::NotFound(format!(
                "No folder at {}",
                dir.display()
            )));
        }
        create_private_dir(&self.scripts)?;
        self.remove_old_scripts();
        let script = session_script(
            dir,
            request.config_dir.as_deref(),
            claude,
            request.resume.as_deref(),
        );
        for attempt in 0..NAME_ATTEMPTS {
            let stamp = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let file = self
                .scripts
                .join(format!("claude-{stamp}-{attempt}.command"));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o700)
                .open(&file)
            {
                Ok(mut handle) => {
                    handle.write_all(script.as_bytes())?;
                    return Ok(file);
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err(AppError::Io(format!(
            "No free script name in {}",
            self.scripts.display()
        )))
    }

    fn remove_old_scripts(&self) {
        let Ok(entries) = fs::read_dir(&self.scripts) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > KEEP_SCRIPTS);
            if old && path.extension().is_some_and(|e| e == "command") {
                let _ = fs::remove_file(path);
            }
        }
    }
}

impl TerminalLauncher for SystemTerminal {
    fn launch(&self, request: &LaunchRequest) -> AppResult<String> {
        let claude = require_claude(&self.home)?;
        let script = self.write_script(request, &claude)?;
        let name = request.terminal.name();
        let output = open_command(request.terminal, &script).output()?;
        if !output.status.success() {
            let _ = fs::remove_file(&script);
            let detail = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::NotFound(format!(
                "Couldn't open {name}; choose another terminal in Settings → Claude Code ({})",
                detail.trim()
            )));
        }
        Ok(format!("Opened Claude Code in {name}"))
    }

    fn unavailable(&self) -> Option<String> {
        find_claude(&self.home)
            .is_none()
            .then(|| CLAUDE_MISSING.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::super::script::launch_script;
    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;

    const CLAUDE: &str = "/w/home/.local/bin/claude";

    fn request(project: Option<&Path>, terminal: TerminalApp) -> LaunchRequest {
        LaunchRequest {
            project: project.map(Path::to_path_buf),
            config_dir: None,
            terminal,
            resume: None,
        }
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn age(path: &Path, by: Duration) {
        OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - by)
            .unwrap();
    }

    fn args(app: TerminalApp, script: &str) -> Vec<String> {
        open_args(app, Path::new(script))
            .into_iter()
            .map(|arg| arg.into_string().unwrap())
            .collect()
    }

    #[test]
    fn terminal_iterm_and_warp_open_the_script_with_open_a() {
        for (app, name) in [
            (TerminalApp::Terminal, "Terminal"),
            (TerminalApp::Iterm, "iTerm"),
            (TerminalApp::Warp, "Warp"),
        ] {
            assert_eq!(
                args(app, "/w/tmp/claude-1.command"),
                ["-a", name, "/w/tmp/claude-1.command"],
                "{name}"
            );
        }
    }

    #[test]
    fn ghostty_runs_the_script_in_a_new_instance_with_e() {
        assert_eq!(
            args(TerminalApp::Ghostty, "/w/tmp/claude-1.command"),
            ["-na", "Ghostty", "--args", "-e", "/w/tmp/claude-1.command"]
        );
    }

    #[test]
    fn a_script_path_with_spaces_stays_one_argument() {
        assert_eq!(
            args(TerminalApp::Terminal, "/w/my tmp/claude 1.command"),
            ["-a", "Terminal", "/w/my tmp/claude 1.command"]
        );
    }

    #[test]
    fn the_script_for_a_project_changes_into_it_and_is_private_to_the_owner() {
        let work = temp_config_dir();
        let project = work.path().join("northwind-notes");
        fs::create_dir(&project).unwrap();
        let scripts = work.path().join("scripts");
        let terminal = SystemTerminal::new(work.path(), &scripts);

        let file = terminal
            .write_script(
                &request(Some(&project), TerminalApp::Terminal),
                Path::new(CLAUDE),
            )
            .unwrap();

        assert_eq!(file.parent(), Some(scripts.as_path()));
        assert_eq!(file.extension().unwrap(), "command");
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            launch_script(&project, None, Path::new(CLAUDE))
        );
        assert_eq!(mode(&file), 0o700);
        assert_eq!(mode(&scripts), 0o700);
    }

    #[test]
    fn without_a_project_the_script_starts_in_the_home_folder() {
        let work = temp_config_dir();
        let home = work.path().join("home");
        fs::create_dir(&home).unwrap();
        let terminal = SystemTerminal::new(&home, &work.path().join("scripts"));

        let file = terminal
            .write_script(&request(None, TerminalApp::Terminal), Path::new(CLAUDE))
            .unwrap();

        assert_eq!(
            fs::read_to_string(file).unwrap(),
            launch_script(&home, None, Path::new(CLAUDE))
        );
    }

    #[test]
    fn the_profile_of_the_request_ends_up_in_the_script() {
        let work = temp_config_dir();
        let terminal = SystemTerminal::new(work.path(), &work.path().join("scripts"));
        let request = LaunchRequest {
            project: None,
            config_dir: Some(work.path().join(".claude-work")),
            terminal: TerminalApp::Terminal,
            resume: None,
        };

        let file = terminal.write_script(&request, Path::new(CLAUDE)).unwrap();

        assert_eq!(
            fs::read_to_string(file).unwrap(),
            launch_script(
                work.path(),
                Some(&work.path().join(".claude-work")),
                Path::new(CLAUDE)
            )
        );
    }

    #[test]
    fn a_request_to_resume_a_session_ends_up_in_the_script() {
        let work = temp_config_dir();
        let terminal = SystemTerminal::new(work.path(), &work.path().join("scripts"));
        let request = LaunchRequest {
            resume: Some("4c5d6e7f-8a9b-4c0d-9e1f-2a3b4c5d6e7f".into()),
            ..request(None, TerminalApp::Terminal)
        };

        let file = terminal.write_script(&request, Path::new(CLAUDE)).unwrap();

        assert_eq!(
            fs::read_to_string(file).unwrap(),
            session_script(
                work.path(),
                None,
                Path::new(CLAUDE),
                Some("4c5d6e7f-8a9b-4c0d-9e1f-2a3b4c5d6e7f")
            )
        );
    }

    #[test]
    fn a_missing_project_folder_is_not_found_and_writes_nothing() {
        let work = temp_config_dir();
        let scripts = work.path().join("scripts");
        let terminal = SystemTerminal::new(work.path(), &scripts);
        let gone = work.path().join("gone");

        let err = terminal
            .write_script(
                &request(Some(&gone), TerminalApp::Terminal),
                Path::new(CLAUDE),
            )
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
        assert_eq!(err.to_string(), format!("No folder at {}", gone.display()));
        assert!(!scripts.exists());
    }

    #[test]
    fn a_project_that_is_a_file_is_not_found() {
        let work = temp_config_dir();
        let file = work.path().join("notes.md");
        fs::write(&file, "").unwrap();
        let terminal = SystemTerminal::new(work.path(), &work.path().join("scripts"));

        let err = terminal
            .write_script(
                &request(Some(&file), TerminalApp::Terminal),
                Path::new(CLAUDE),
            )
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[test]
    fn each_script_gets_its_own_file() {
        let work = temp_config_dir();
        let terminal = SystemTerminal::new(work.path(), &work.path().join("scripts"));
        let request = request(None, TerminalApp::Terminal);

        let first = terminal.write_script(&request, Path::new(CLAUDE)).unwrap();
        let second = terminal.write_script(&request, Path::new(CLAUDE)).unwrap();

        assert_ne!(first, second);
        assert!(first.exists() && second.exists());
    }

    #[test]
    fn a_looser_scripts_folder_is_made_private_again() {
        let work = temp_config_dir();
        let scripts = work.path().join("scripts");
        fs::create_dir(&scripts).unwrap();
        fs::set_permissions(&scripts, fs::Permissions::from_mode(0o755)).unwrap();
        let terminal = SystemTerminal::new(work.path(), &scripts);

        terminal
            .write_script(&request(None, TerminalApp::Terminal), Path::new(CLAUDE))
            .unwrap();

        assert_eq!(mode(&scripts), 0o700);
    }

    #[test]
    fn scripts_older_than_an_hour_are_removed_while_other_files_stay() {
        let work = temp_config_dir();
        let scripts = work.path().join("scripts");
        fs::create_dir(&scripts).unwrap();
        let stale = scripts.join("claude-1.command");
        let stale_other = scripts.join("notes.txt");
        let recent = scripts.join("claude-2.command");
        for file in [&stale, &stale_other, &recent] {
            fs::write(file, "").unwrap();
        }
        age(&stale, Duration::from_secs(2 * 60 * 60));
        age(&stale_other, Duration::from_secs(2 * 60 * 60));
        age(&recent, Duration::from_secs(30 * 60));
        let terminal = SystemTerminal::new(work.path(), &scripts);

        let written = terminal
            .write_script(&request(None, TerminalApp::Terminal), Path::new(CLAUDE))
            .unwrap();

        assert!(!stale.exists());
        assert!(stale_other.exists());
        assert!(recent.exists());
        assert!(written.exists());
    }

    #[test]
    fn launching_is_available_when_claude_is_installed_in_the_home_folder() {
        let work = temp_config_dir();
        let bin = work.path().join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("claude"), "").unwrap();
        let terminal = SystemTerminal::new(work.path(), &work.path().join("scripts"));

        assert_eq!(terminal.unavailable(), None);
    }
}
