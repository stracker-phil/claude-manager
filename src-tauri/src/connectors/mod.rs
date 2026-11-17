//! Connectors: the MCP servers Claude Code reports with `claude mcp list`, claude.ai connectors included.
//! `McpList` is the boundary: `ClaudeCli` runs the real command; the debug build and the tests use the stand-in
//! in `test_support::fakes` (ADR 0021, ADR 0022). Running a local program is no network code (ADR 0016).

pub mod listing;
pub mod locate;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::claude_paths::Profile;
use crate::error::{AppError, AppResult};
use crate::terminal::script::is_inherited;

/// Where `claude` is installed, in order, home-relative first; an app started from the Dock has no shell `PATH`.
const CLAUDE_IN_HOME: &[&str] = &[".local/bin/claude", ".claude/local/claude"];
const CLAUDE_ABSOLUTE: &[&str] = &["/opt/homebrew/bin/claude", "/usr/local/bin/claude"];
/// Put before the app's own `PATH` for `claude`, which an app started from the Dock lacks; home-relative first.
const PATH_IN_HOME: &[&str] = &[".local/bin"];
const PATH_ABSOLUTE: &[&str] = &[
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/usr/bin",
    "/bin",
    "/usr/sbin",
    "/sbin",
];
/// `claude mcp list` health-checks every server, which can take a while; after this it is stopped.
const LIST_TIMEOUT: Duration = Duration::from_secs(90);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// The text `claude mcp list` prints for `profile`, run in `project` (or the home folder).
pub trait McpList: Send + Sync {
    fn list(&self, profile: &Profile, project: Option<&Path>) -> AppResult<String>;
}

/// The installed `claude` command.
pub struct ClaudeCli {
    home: PathBuf,
    timeout: Duration,
}

impl ClaudeCli {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            timeout: LIST_TIMEOUT,
        }
    }

    /// Stops `claude mcp list` after `timeout` instead of the default 90 seconds.
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Self { timeout, ..self }
    }

    /// The installed `claude`, waiting for the login shell's answer while it is still being asked.
    fn program(&self) -> AppResult<PathBuf> {
        find_in_fixed_places(&self.home)
            .or_else(locate::found_waiting)
            .ok_or_else(|| AppError::NotFound(CLAUDE_MISSING.into()))
    }

    /// Starts looking for `claude` through a login shell when it isn't in a fixed place (on its own thread).
    pub fn look_up(&self) {
        locate::arm(find_in_fixed_places(&self.home));
    }

    /// `PATH` for `claude`: its own folder (where npm or nvm put `node` too), the usual places, then the app's.
    fn path_for(&self, program: &Path) -> std::ffi::OsString {
        let own = program.parent().map(Path::to_path_buf);
        let in_home = PATH_IN_HOME.iter().map(|dir| self.home.join(dir));
        let absolute = PATH_ABSOLUTE.iter().map(PathBuf::from);
        let inherited = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
            .unwrap_or_default();
        let mut dirs: Vec<PathBuf> = Vec::new();
        for dir in own
            .into_iter()
            .chain(in_home)
            .chain(absolute)
            .chain(inherited)
        {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        std::env::join_paths(dirs).unwrap_or_default()
    }
}

/// The message when `claude` isn't installed.
pub const CLAUDE_MISSING: &str = "Claude Code's `claude` command isn't installed";

/// The installed `claude` command: where its installers put it, home-relative first, else where a login shell
/// found it (`locate`, once it answered).
pub fn find_claude(home: &Path) -> Option<PathBuf> {
    find_in_fixed_places(home).or_else(locate::found)
}

fn find_in_fixed_places(home: &Path) -> Option<PathBuf> {
    let in_home = CLAUDE_IN_HOME.iter().map(|location| home.join(location));
    let absolute = CLAUDE_ABSOLUTE.iter().map(PathBuf::from);
    in_home.chain(absolute).find(|path| path.is_file())
}

/// Reload: asks the login shell again when the lookup was armed.
pub fn reload_lookup(home: &Path) {
    locate::reload(find_in_fixed_places(home));
}

/// The installed `claude` command, or not found with `CLAUDE_MISSING`.
pub fn require_claude(home: &Path) -> AppResult<PathBuf> {
    find_claude(home).ok_or_else(|| AppError::NotFound(CLAUDE_MISSING.into()))
}

impl McpList for ClaudeCli {
    /// Runs as in a fresh terminal: without what a parent Claude session passed down (`ENABLE_CLAUDEAI_MCP_SERVERS=0`
    /// would hide the claude.ai connectors), with the profile's `CLAUDE_CONFIG_DIR`, a `PATH` that finds `claude`
    /// and `node`, and the user and home Claude Code finds its login in the Keychain by.
    fn list(&self, profile: &Profile, project: Option<&Path>) -> AppResult<String> {
        let program = self.program()?;
        let mut command = Command::new(&program);
        command
            .args(["mcp", "list"])
            .current_dir(project.unwrap_or(&self.home));
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(is_inherited) {
                command.env_remove(name);
            }
        }
        if let Some(dir) = profile.config_dir_env() {
            command.env("CLAUDE_CONFIG_DIR", dir);
        }
        command
            .env("PATH", self.path_for(&program))
            .env("NO_COLOR", "1");
        if std::env::var_os("HOME").is_none() {
            command.env("HOME", &self.home);
        }
        if std::env::var_os("USER").is_none()
            && let Some(user) = self.home.file_name()
        {
            command.env("USER", user);
        }
        if std::env::var_os("LOGNAME").is_none() {
            let user = std::env::var_os("USER").or_else(|| self.home.file_name().map(Into::into));
            if let Some(user) = user {
                command.env("LOGNAME", user);
            }
        }
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        run_with_timeout(child, self.timeout)
    }
}

/// Waits for `child` at most `timeout`, reading its output meanwhile so a full pipe can't block it; kills it
/// when the time is up.
fn run_with_timeout(mut child: Child, timeout: Duration) -> AppResult<String> {
    let stdout = read_in_background(child.stdout.take());
    let stderr = read_in_background(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AppError::Io(format!(
                "`claude mcp list` didn't answer within {} seconds",
                timeout.as_secs()
            )));
        }
        thread::sleep(POLL_INTERVAL);
    };
    let stdout = stdout.join().unwrap_or_default();
    if !status.success() {
        let stderr = stderr.join().unwrap_or_default();
        return Err(AppError::Io(format!(
            "`claude mcp list` failed: {}",
            stderr.trim()
        )));
    }
    Ok(stdout)
}

fn read_in_background(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::claude_paths::ClaudePaths;

    /// A home folder whose `.local/bin/claude` is a shell script with `body`.
    fn home_with_claude(body: &str) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        let script = bin.join("claude");
        fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        home
    }

    #[test]
    fn claude_is_found_where_the_installer_puts_it_in_the_home_folder() {
        let home = home_with_claude("");

        assert_eq!(
            find_claude(home.path()),
            Some(home.path().join(".local/bin/claude"))
        );
    }

    #[test]
    fn the_local_bin_claude_wins_over_the_claude_local_one() {
        let home = home_with_claude("");
        let local = home.path().join(".claude/local");
        fs::create_dir_all(&local).unwrap();
        fs::write(local.join("claude"), "").unwrap();

        assert_eq!(
            find_claude(home.path()),
            Some(home.path().join(".local/bin/claude"))
        );
    }

    #[test]
    fn the_claude_local_install_is_found_without_a_local_bin_one() {
        let home = tempfile::tempdir().unwrap();
        let local = home.path().join(".claude/local");
        fs::create_dir_all(&local).unwrap();
        fs::write(local.join("claude"), "").unwrap();

        assert_eq!(
            find_claude(home.path()),
            Some(home.path().join(".claude/local/claude"))
        );
    }

    #[test]
    fn a_folder_named_claude_is_not_the_command() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join(".local/bin/claude")).unwrap();

        assert_ne!(
            find_claude(home.path()),
            Some(home.path().join(".local/bin/claude"))
        );
    }

    #[test]
    fn the_listing_is_what_the_command_prints_for_mcp_list() {
        let home =
            home_with_claude("echo \"args: $*\"\necho \"config: ${CLAUDE_CONFIG_DIR:-none}\"");
        let profile = ClaudePaths::real(home.path()).default_profile();

        let output = ClaudeCli::new(home.path()).list(&profile, None).unwrap();

        assert_eq!(output, "args: mcp list\nconfig: none\n");
    }

    #[test]
    fn another_profile_is_passed_as_the_config_dir() {
        let home = home_with_claude("echo \"config: ${CLAUDE_CONFIG_DIR:-none}\"");
        let work = home.path().join(".claude-work");
        let profile = ClaudePaths::real(home.path()).profile(&work);

        let output = ClaudeCli::new(home.path()).list(&profile, None).unwrap();

        assert_eq!(output, format!("config: {}\n", work.display()));
    }

    fn environment_of_the_command(home: &tempfile::TempDir, profile: &Profile) -> Vec<String> {
        let output = ClaudeCli::new(home.path()).list(profile, None).unwrap();
        output.lines().map(str::to_string).collect()
    }

    #[test]
    fn the_command_does_not_inherit_what_a_parent_claude_session_passes_down() {
        let home = home_with_claude("env");
        let work = home.path().join(".claude-work");
        let profile = ClaudePaths::real(home.path()).profile(&work);

        let lines = environment_of_the_command(&home, &profile);

        let inherited: Vec<&String> = lines
            .iter()
            .filter(|line| {
                let name = line.split('=').next().unwrap_or_default();
                name != "CLAUDE_CONFIG_DIR" && is_inherited(name)
            })
            .collect();
        assert_eq!(inherited, Vec::<&String>::new());
        assert!(lines.contains(&format!("CLAUDE_CONFIG_DIR={}", work.display())));
    }

    #[test]
    fn the_command_runs_without_color_and_finds_claude_and_node_on_its_path() {
        let home = home_with_claude("env");
        let profile = ClaudePaths::real(home.path()).default_profile();

        let lines = environment_of_the_command(&home, &profile);

        assert!(lines.contains(&"NO_COLOR=1".to_string()));
        let path = lines
            .iter()
            .find_map(|line| line.strip_prefix("PATH="))
            .unwrap();
        let dirs: Vec<PathBuf> = std::env::split_paths(path).collect();
        assert_eq!(dirs[0], home.path().join(".local/bin"));
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"] {
            assert!(dirs.contains(&PathBuf::from(dir)), "{dir}");
        }
    }

    #[test]
    fn a_command_that_fails_reports_what_it_wrote_to_stderr() {
        let home = home_with_claude("echo 'not logged in' >&2\nexit 3");
        let profile = ClaudePaths::real(home.path()).default_profile();

        let err = ClaudeCli::new(home.path())
            .list(&profile, None)
            .unwrap_err();

        assert_eq!(
            err,
            AppError::Io("`claude mcp list` failed: not logged in".into())
        );
    }

    #[test]
    fn a_command_that_does_not_answer_in_time_is_stopped_with_an_io_error() {
        let home = home_with_claude("exec sleep 30");
        let profile = ClaudePaths::real(home.path()).default_profile();

        let err = ClaudeCli::new(home.path())
            .with_timeout(Duration::from_secs(1))
            .list(&profile, None)
            .unwrap_err();

        assert_eq!(
            err,
            AppError::Io("`claude mcp list` didn't answer within 1 seconds".into())
        );
    }
}
