//! Finds `claude` for an app started from the Dock, which has no shell PATH: a login shell is asked once on its own
//! thread and the answer is kept until Reload.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Condvar, LazyLock, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::lock::MutexExt;

/// The shell asked, and how long it may take (it reads the owner's shell profile).
const LOGIN_SHELL: &str = "/bin/zsh";
const LOOKUP: &str = "command -v claude";
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq, Eq)]
enum Lookup {
    /// Not armed: nothing is asked (tests, the debug build's stand-in).
    Off,
    Asking,
    Done(Option<PathBuf>),
}

struct Located {
    lookup: Mutex<Lookup>,
    done: Condvar,
}

static LOCATED: LazyLock<Located> = LazyLock::new(|| Located {
    lookup: Mutex::new(Lookup::Off),
    done: Condvar::new(),
});

/// Asks the login shell for `claude` on its own thread, unless one of the fixed places (`fixed`) has it. Called
/// at start where the real `ClaudeCli` runs, and again by `reload`.
pub fn arm(fixed: Option<PathBuf>) {
    let located = &*LOCATED;
    let mut lookup = located.lookup.lock_unpoisoned();
    if *lookup == Lookup::Asking {
        return;
    }
    if fixed.is_some() {
        *lookup = Lookup::Done(None);
        return;
    }
    *lookup = Lookup::Asking;
    drop(lookup);
    let answer = Answer(None);
    let spawned = thread::Builder::new()
        .name("find claude".into())
        .spawn(move || {
            let mut answer = answer;
            answer.0 = ask_login_shell();
        });
    if let Err(e) = spawned {
        log::warn!("Couldn't start looking for claude: {e}");
    }
}

/// The lookup's answer, given when dropped: also when asking panicked or its thread didn't start, so
/// `found_waiting` never waits for an answer that can't come.
struct Answer(Option<PathBuf>);

impl Drop for Answer {
    fn drop(&mut self) {
        finish(self.0.take());
    }
}

/// Asks again when the lookup was armed; the CLI may have been installed or moved meanwhile.
pub fn reload(fixed: Option<PathBuf>) {
    if *LOCATED.lookup.lock_unpoisoned() != Lookup::Off {
        arm(fixed);
    }
}

fn finish(found: Option<PathBuf>) {
    let located = &*LOCATED;
    *located.lookup.lock_unpoisoned() = Lookup::Done(found);
    located.done.notify_all();
}

/// What the login shell found, without waiting for a lookup that is still running.
pub fn found() -> Option<PathBuf> {
    match &*LOCATED.lookup.lock_unpoisoned() {
        // The CLI may have been removed since the lookup.
        Lookup::Done(found) => found.clone().filter(|path| path.is_file()),
        _ => None,
    }
}

/// What the login shell found, waiting for a lookup that is still running.
pub fn found_waiting() -> Option<PathBuf> {
    let located = &*LOCATED;
    let mut lookup = located.lookup.lock_unpoisoned();
    while *lookup == Lookup::Asking {
        lookup = located
            .done
            .wait(lookup)
            .unwrap_or_else(PoisonError::into_inner);
    }
    drop(lookup);
    found()
}

/// The last line `command -v claude` prints in a login shell, when it is an absolute path to a file.
fn ask_login_shell() -> Option<PathBuf> {
    let mut shell = Command::new(LOGIN_SHELL);
    shell.args(["-l", "-c", LOOKUP]);
    let output = super::run_with_timeout(shell, LOOKUP_TIMEOUT).ok()?;
    located_in(&output)
}

fn located_in(output: &str) -> Option<PathBuf> {
    let path = Path::new(
        output
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())?,
    );
    (path.is_absolute() && path.is_file()).then(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn file_at(dir: &tempfile::TempDir, relative: &str) -> PathBuf {
        let path = dir.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "#!/bin/sh\n").unwrap();
        path
    }

    #[test]
    fn the_path_the_shell_printed_is_found_when_it_is_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let claude = file_at(&dir, "nvm/bin/claude");

        assert_eq!(located_in(&format!("{}\n", claude.display())), Some(claude));
    }

    #[test]
    fn only_the_last_non_empty_line_counts_whatever_the_shell_profile_printed_before() {
        let dir = tempfile::tempdir().unwrap();
        let claude = file_at(&dir, "asdf/shims/claude");
        let decoy = file_at(&dir, "decoy/claude");

        let output = format!(
            "Welcome back\n{}\n\n  {}  \n\n",
            decoy.display(),
            claude.display()
        );

        assert_eq!(located_in(&output), Some(claude));
    }

    #[test]
    fn a_relative_path_an_alias_a_missing_file_a_folder_or_no_output_find_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("bin");
        fs::create_dir_all(&folder).unwrap();
        let missing = dir.path().join("gone/claude");

        for output in [
            "claude".to_string(),
            "alias claude='npx claude'".to_string(),
            format!("{}", missing.display()),
            format!("{}", folder.display()),
            String::new(),
            "  \n\n".to_string(),
        ] {
            assert_eq!(located_in(&output), None, "{output:?}");
        }
    }
}
