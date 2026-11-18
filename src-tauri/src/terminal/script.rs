//! The `.command` script a terminal app runs to start Claude Code: it deletes itself, drops what a parent Claude
//! session passed down, changes into the folder, runs `claude` in a login shell on the profile and leaves that shell
//! open when it ends.

use std::path::Path;

/// Prefixes of the variables a parent Claude session passes down (e.g. `ENABLE_CLAUDEAI_MCP_SERVERS=0` hides the
/// claude.ai connectors); `CLAUDECODE` is matched whole.
const INHERITED_PREFIXES: &[&str] = &["ANTHROPIC_", "CLAUDE_", "ENABLE_CLAUDEAI_"];
const INHERITED_NAMES: &[&str] = &["CLAUDECODE"];

/// Whether the variable is one a parent Claude session passes down, so a new session must not inherit it.
pub fn is_inherited(name: &str) -> bool {
    INHERITED_NAMES.contains(&name)
        || INHERITED_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// Single-quoted for `sh`: safe for any text, quotes and newlines included.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn inherited_pattern() -> String {
    let prefixes = INHERITED_PREFIXES.iter().map(|prefix| format!("{prefix}*"));
    let names = INHERITED_NAMES.iter().map(|name| (*name).to_string());
    prefixes.chain(names).collect::<Vec<_>>().join("|")
}

/// `claude` on the profile in `config_dir` (`None`: the default profile, so `CLAUDE_CONFIG_DIR` is unset). `env`
/// works the same in every shell and wins over a `CLAUDE_CONFIG_DIR` set in the shell's profile.
fn claude_command(claude: &Path, config_dir: Option<&Path>) -> String {
    let claude = quote(&claude.to_string_lossy());
    match config_dir {
        Some(dir) => format!(
            "env CLAUDE_CONFIG_DIR={} {claude}",
            quote(&dir.to_string_lossy())
        ),
        None => format!("env -u CLAUDE_CONFIG_DIR {claude}"),
    }
}

pub fn launch_script(dir: &Path, config_dir: Option<&Path>, claude: &Path) -> String {
    session_script(dir, config_dir, claude, None)
}

/// `launch_script` that resumes the session `resume` (`claude --resume <id>`) instead of starting a new one.
pub fn session_script(
    dir: &Path,
    config_dir: Option<&Path>,
    claude: &Path,
    resume: Option<&str>,
) -> String {
    let command = match resume {
        Some(id) => format!(
            "{} --resume {}",
            claude_command(claude, config_dir),
            quote(id)
        ),
        None => claude_command(claude, config_dir),
    };
    format!(
        r#"#!/bin/sh
rm -f "$0"
for name in $(env | sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p'); do
  case "$name" in {pattern}) unset "$name" ;; esac
done
cd {dir} || exit 1
clear
"${{SHELL:-/bin/zsh}}" -l -i -c {command}
exec "${{SHELL:-/bin/zsh}}" -l -i
"#,
        pattern = inherited_pattern(),
        dir = quote(&dir.to_string_lossy()),
        command = quote(&command),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::Command;

    use super::*;
    use crate::test_support::temp_config_dir;

    const LOGIN_SHELL: &str = "\"${SHELL:-/bin/zsh}\" -l -i -c ";

    fn lines(script: &str) -> Vec<&str> {
        script.lines().collect()
    }

    fn executable(path: &Path, body: &str) {
        fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The text `sh` makes of the quoted command the script hands the login shell.
    fn command_the_shell_receives(script: &str) -> String {
        let start = script
            .find(LOGIN_SHELL)
            .expect("the script runs claude in a login shell");
        let (quoted, _) = script[start + LOGIN_SHELL.len()..]
            .split_once("\nexec ")
            .expect("the login shell is left open afterwards");
        let output = Command::new("/bin/sh")
            .args(["-c", &format!("printf %s {quoted}")])
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn the_script_for_the_default_profile_unsets_the_config_dir_and_runs_claude_in_the_folder() {
        let script = launch_script(
            Path::new("/w/projects/acme-api"),
            None,
            Path::new("/w/home/.local/bin/claude"),
        );

        assert_eq!(
            lines(&script),
            [
                "#!/bin/sh",
                r#"rm -f "$0""#,
                r#"for name in $(env | sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p'); do"#,
                r#"  case "$name" in ANTHROPIC_*|CLAUDE_*|ENABLE_CLAUDEAI_*|CLAUDECODE) unset "$name" ;; esac"#,
                "done",
                "cd '/w/projects/acme-api' || exit 1",
                "clear",
                r#""${SHELL:-/bin/zsh}" -l -i -c 'env -u CLAUDE_CONFIG_DIR '\''/w/home/.local/bin/claude'\'''"#,
                r#"exec "${SHELL:-/bin/zsh}" -l -i"#,
            ]
        );
    }

    #[test]
    fn another_profile_is_passed_to_claude_as_its_config_dir() {
        let script = launch_script(
            Path::new("/w/projects/acme-api"),
            Some(Path::new("/w/home/.claude-work")),
            Path::new("/w/home/.local/bin/claude"),
        );

        assert_eq!(
            command_the_shell_receives(&script),
            "env CLAUDE_CONFIG_DIR='/w/home/.claude-work' '/w/home/.local/bin/claude'"
        );
    }

    #[test]
    fn the_default_profile_command_removes_the_config_dir() {
        let script = launch_script(
            Path::new("/w/projects/acme-api"),
            None,
            Path::new("/w/home/.local/bin/claude"),
        );

        assert_eq!(
            command_the_shell_receives(&script),
            "env -u CLAUDE_CONFIG_DIR '/w/home/.local/bin/claude'"
        );
    }

    #[test]
    fn a_session_script_resumes_the_session_by_its_id() {
        let id = "4c5d6e7f-8a9b-4c0d-9e1f-2a3b4c5d6e7f";
        for (config_dir, expected) in [
            (
                None,
                format!("env -u CLAUDE_CONFIG_DIR '/w/home/.local/bin/claude' --resume '{id}'"),
            ),
            (
                Some(Path::new("/w/home/.claude-work")),
                format!(
                    "env CLAUDE_CONFIG_DIR='/w/home/.claude-work' '/w/home/.local/bin/claude' --resume '{id}'"
                ),
            ),
        ] {
            let script = session_script(
                Path::new("/w/projects/acme-api"),
                config_dir,
                Path::new("/w/home/.local/bin/claude"),
                Some(id),
            );

            assert_eq!(
                command_the_shell_receives(&script),
                expected,
                "{config_dir:?}"
            );
        }
    }

    #[test]
    fn a_session_script_without_an_id_is_the_launch_script() {
        let dir = Path::new("/w/projects/acme-api");
        let claude = Path::new("/w/home/.local/bin/claude");

        assert_eq!(
            session_script(dir, None, claude, None),
            launch_script(dir, None, claude)
        );
    }

    #[test]
    fn a_hostile_session_id_stays_one_word() {
        let id = "x'; touch pwned; echo '";

        let script = session_script(
            Path::new("/w/projects/acme-api"),
            None,
            Path::new("/w/home/.local/bin/claude"),
            Some(id),
        );

        assert_eq!(
            command_the_shell_receives(&script),
            format!(
                "env -u CLAUDE_CONFIG_DIR '/w/home/.local/bin/claude' --resume {}",
                quote(id)
            )
        );
    }

    #[test]
    fn paths_with_spaces_quotes_and_newlines_stay_single_words() {
        for dir in [
            "/w/My Projects/acme api",
            "/w/it's here",
            "/w/line\nbreak",
            "/w/$HOME `id` \"x\"; touch pwned #",
        ] {
            let script = launch_script(
                Path::new(dir),
                Some(Path::new(dir)),
                Path::new("/w/home/.local/bin/claude"),
            );

            let start = script.find("\ncd ").unwrap() + "\ncd ".len();
            let end = script.find(" || exit 1\n").unwrap();
            let printed = Command::new("/bin/sh")
                .args(["-c", &format!("printf %s {}", &script[start..end])])
                .output()
                .unwrap();
            assert_eq!(String::from_utf8(printed.stdout).unwrap(), dir, "{dir:?}");
            assert_eq!(
                command_the_shell_receives(&script),
                format!(
                    "env CLAUDE_CONFIG_DIR={} '/w/home/.local/bin/claude'",
                    quote(dir)
                ),
                "{dir:?}"
            );
        }
    }

    #[test]
    fn a_hostile_config_dir_and_claude_path_run_no_extra_commands() {
        let work = temp_config_dir();
        let marker = work.path().join("pwned");
        let record = work.path().join("record");
        let bin = work.path().join("it's a bin");
        fs::create_dir_all(&bin).unwrap();
        let claude = bin.join("claude");
        executable(
            &claude,
            &format!(
                "printf '%s' \"$CLAUDE_CONFIG_DIR\" > '{}'",
                record.display()
            ),
        );
        let config = format!("/w/x'; touch '{}'; echo '", marker.display());

        let script = launch_script(work.path(), Some(Path::new(&config)), &claude);
        let status = Command::new("/bin/sh")
            .args(["-c", &command_the_shell_receives(&script)])
            .status()
            .unwrap();

        assert!(status.success());
        assert!(!marker.exists());
        assert_eq!(fs::read_to_string(&record).unwrap(), config);
    }

    #[test]
    fn quoting_round_trips_any_text_through_sh() {
        for text in [
            "plain",
            "with space",
            "it's",
            "'",
            "a'b'c",
            "a\nb",
            "$HOME `x` \"q\" \\ ; & | *",
            "",
            "ünïcode ✓",
        ] {
            let output = Command::new("/bin/sh")
                .args(["-c", &format!("printf %s {}", quote(text))])
                .output()
                .unwrap();
            assert_eq!(String::from_utf8(output.stdout).unwrap(), text, "{text:?}");
        }
    }

    #[test]
    fn quote_wraps_text_in_single_quotes_and_escapes_embedded_ones() {
        for (text, expected) in [("plain", "'plain'"), ("it's", r"'it'\''s'"), ("", "''")] {
            assert_eq!(quote(text), expected, "{text:?}");
        }
    }

    #[test]
    fn inherited_variables_are_the_ones_a_parent_claude_session_passes_down() {
        for (name, inherited) in [
            ("ANTHROPIC_API_KEY", true),
            ("ANTHROPIC_", true),
            ("CLAUDE_CONFIG_DIR", true),
            ("CLAUDE_CODE_ENTRYPOINT", true),
            ("ENABLE_CLAUDEAI_MCP_SERVERS", true),
            ("CLAUDECODE", true),
            ("CLAUDECODEX", false),
            ("CLAUDE", false),
            ("MY_CLAUDE_HOME", false),
            ("ENABLE_OTHER", false),
            ("PATH", false),
            ("HOME", false),
            ("", false),
        ] {
            assert_eq!(is_inherited(name), inherited, "{name}");
        }
    }

    struct Run {
        log: String,
        script_deleted: bool,
        project: PathBuf,
    }

    /// Runs the whole script with a recording stand-in for the login shell and a polluted environment.
    fn run_script(project_name: &str) -> Run {
        let work = temp_config_dir();
        let project = work.path().join(project_name);
        fs::create_dir_all(&project).unwrap();
        let log = work.path().join("log");
        let shell = work.path().join("shell");
        executable(
            &shell,
            &format!(
                r#"printf '%s|%s|%s|%s|%s|%s|%s\n' "$(pwd -P)" "$*" "${{ANTHROPIC_API_KEY-unset}}" "${{CLAUDECODE-unset}}" "${{CLAUDE_CONFIG_DIR-unset}}" "${{ENABLE_CLAUDEAI_MCP_SERVERS-unset}}" "${{KEEP_ME-unset}}${{CLAUDECODEX-unset}}" >> '{}'"#,
                log.display()
            ),
        );
        let script = work.path().join("launch.command");
        let claude = Path::new("/w/home/.local/bin/claude");
        fs::write(&script, launch_script(&project, None, claude)).unwrap();
        let status = Command::new("/bin/sh")
            .arg(&script)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("TERM", "dumb")
            .env("SHELL", &shell)
            .env("ANTHROPIC_API_KEY", "secret")
            .env("CLAUDECODE", "1")
            .env("CLAUDE_CONFIG_DIR", "/elsewhere")
            .env("ENABLE_CLAUDEAI_MCP_SERVERS", "0")
            .env("KEEP_ME", "kept")
            .env("CLAUDECODEX", "-x")
            .status()
            .unwrap();
        assert!(status.success());
        Run {
            log: fs::read_to_string(&log).unwrap(),
            script_deleted: !script.exists(),
            project: fs::canonicalize(&project).unwrap(),
        }
    }

    #[test]
    fn running_the_script_drops_inherited_variables_changes_folder_and_deletes_itself() {
        let run = run_script("northwind notes");

        let command = "env -u CLAUDE_CONFIG_DIR '/w/home/.local/bin/claude'";
        let first = format!(
            "{}|-l -i -c {command}|unset|unset|unset|unset|kept-x\n",
            run.project.display()
        );
        let second = format!(
            "{}|-l -i|unset|unset|unset|unset|kept-x\n",
            run.project.display()
        );
        assert_eq!(run.log, format!("{first}{second}"));
        assert!(run.script_deleted);
    }

    #[test]
    fn running_the_script_enters_a_folder_with_a_quote_in_its_name() {
        let run = run_script("it's a project");

        assert!(
            run.log.starts_with(&format!("{}|", run.project.display())),
            "{}",
            run.log
        );
    }

    #[test]
    fn a_missing_project_folder_stops_the_script_before_claude_starts() {
        let work = temp_config_dir();
        let log = work.path().join("log");
        let shell = work.path().join("shell");
        executable(&shell, &format!("echo started >> '{}'", log.display()));
        let file = work.path().join("launch.command");
        fs::write(
            &file,
            launch_script(
                &work.path().join("gone"),
                None,
                Path::new("/w/home/.local/bin/claude"),
            ),
        )
        .unwrap();

        let status = Command::new("/bin/sh")
            .arg(&file)
            .env("SHELL", &shell)
            .env("TERM", "dumb")
            .status()
            .unwrap();

        assert_eq!(status.code(), Some(1));
        assert!(!log.exists());
    }
}
