//! Runs a program with a timeout, as Launcher's `run/system.rs` `capture`: in its own process group, so stopping it
//! stops what it started; its output read meanwhile up to a cap; and once it ended, its output waited for only
//! briefly, since something it left running can hold the pipes open for as long as it lives.

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::lock::MutexExt;

/// Captured output stops growing here.
const MAX_OUTPUT: usize = 512 * 1024;
/// How long a command that was told to stop may take before it is killed.
const STOP_GRACE: Duration = Duration::from_secs(2);
/// How long the output of an ended command is waited for.
const OUTPUT_GRACE: Duration = Duration::from_millis(500);
const POLL_INTERVAL: Duration = Duration::from_millis(25);

/// What a finished (or stopped) command printed.
#[derive(Debug)]
pub struct Ran {
    /// `None` when it couldn't be waited for.
    pub status: Option<ExitStatus>,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    pub fn ok(&self) -> bool {
        !self.timed_out && self.status.is_some_and(|status| status.success())
    }
}

/// Runs `command` for at most `timeout`; then asks its process group to stop and kills it after `STOP_GRACE`.
pub fn capture(mut command: Command, timeout: Duration) -> std::io::Result<Ran> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let stdout = Printed::default();
    let stderr = Printed::default();
    let readers = [
        child
            .stdout
            .take()
            .map(|pipe| collect(pipe, stdout.clone())),
        child
            .stderr
            .take()
            .map(|pipe| collect(pipe, stderr.clone())),
    ];
    let (status, timed_out) = wait_until(&mut child, timeout);
    finish_reading(readers.into_iter().flatten().collect());
    Ok(Ran {
        status,
        timed_out,
        stdout: text_of(&stdout),
        stderr: text_of(&stderr),
    })
}

fn signal_group(child: &Child, signal: libc::c_int) {
    // SAFETY: killpg only sends a signal; the group id is the child's own pid (process_group(0)).
    unsafe {
        libc::killpg(child.id() as libc::pid_t, signal);
    }
}

/// What a command printed, as bytes: a character can arrive in two reads, so the text is made at the end.
type Printed = Arc<Mutex<Vec<u8>>>;

fn text_of(printed: &Printed) -> String {
    String::from_utf8_lossy(&std::mem::take(&mut *printed.lock_unpoisoned())).into_owned()
}

/// Appends what `source` prints to `target` up to `MAX_OUTPUT`; reads on past that, so the command never waits
/// for its output to be taken.
fn collect(mut source: impl Read + Send + 'static, target: Printed) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        while let Ok(n) = source.read(&mut buffer) {
            if n == 0 {
                break;
            }
            let mut target = target.lock_unpoisoned();
            if target.len() < MAX_OUTPUT {
                target.extend_from_slice(&buffer[..n]);
            }
        }
    })
}

/// Waits for the readers of an ended command, at most `OUTPUT_GRACE`: one whose pipe is still held open by
/// something the command left running is left behind and ends with it.
fn finish_reading(readers: Vec<thread::JoinHandle<()>>) {
    let deadline = Instant::now() + OUTPUT_GRACE;
    while readers.iter().any(|reader| !reader.is_finished()) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
}

/// The child's exit status once it ended before `deadline`; `None` while it still runs then.
fn exit_by(child: &mut Child, deadline: Instant) -> std::io::Result<Option<ExitStatus>> {
    loop {
        match child.try_wait()? {
            Some(status) => return Ok(Some(status)),
            None if Instant::now() >= deadline => return Ok(None),
            None => thread::sleep(POLL_INTERVAL),
        }
    }
}

/// Waits for `child` until `timeout`; returns its exit status and whether the timeout stopped it.
fn wait_until(child: &mut Child, timeout: Duration) -> (Option<ExitStatus>, bool) {
    match exit_by(child, Instant::now() + timeout) {
        Ok(Some(status)) => (Some(status), false),
        Ok(None) => {
            signal_group(child, libc::SIGTERM);
            let stopped = exit_by(child, Instant::now() + STOP_GRACE).ok().flatten();
            let status = stopped.or_else(|| {
                signal_group(child, libc::SIGKILL);
                child.wait().ok()
            });
            (status, true)
        }
        Err(_) => (None, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    fn is_running(pid: &str) -> bool {
        Command::new("/bin/kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    #[test]
    fn a_command_that_leaves_a_process_holding_its_output_returns_without_waiting_for_it() {
        let started = Instant::now();

        let ran = capture(shell("sleep 5 & echo started"), Duration::from_secs(10)).unwrap();

        assert!(started.elapsed() < Duration::from_millis(2500));
        assert!(ran.ok(), "{ran:?}");
        assert_eq!(ran.stdout, "started\n");
    }

    #[test]
    fn a_command_that_ignores_sigterm_is_killed_after_the_grace() {
        let started = Instant::now();

        let ran = capture(
            shell("trap '' TERM; while true; do sleep 0.2; done"),
            Duration::from_millis(300),
        )
        .unwrap();

        assert!(ran.timed_out);
        assert!(!ran.ok());
        assert!(started.elapsed() < Duration::from_secs(6));
    }

    #[test]
    fn stopping_a_command_also_stops_what_it_started() {
        let ran = capture(
            shell("sleep 30 & echo $!; wait"),
            Duration::from_millis(300),
        )
        .unwrap();
        let pid = ran.stdout.trim().to_string();

        let deadline = Instant::now() + Duration::from_secs(3);
        while is_running(&pid) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }

        assert!(ran.timed_out);
        assert!(!pid.is_empty());
        assert!(!is_running(&pid), "pid {pid} still runs");
    }

    #[test]
    fn output_stops_growing_at_the_cap_and_the_command_still_finishes() {
        let ran = capture(
            shell("head -c 2000000 /dev/zero | tr '\\0' a"),
            Duration::from_secs(10),
        )
        .unwrap();

        assert!(ran.ok(), "status {:?}", ran.status);
        assert!(ran.stdout.len() >= MAX_OUTPUT);
        assert!(ran.stdout.len() < MAX_OUTPUT + 8192);
    }

    #[test]
    fn stdout_and_stderr_are_kept_apart_and_multi_byte_text_arrives_whole() {
        let ran = capture(
            shell("printf 'é%.0s' $(seq 10000); echo oops >&2"),
            Duration::from_secs(10),
        )
        .unwrap();

        assert_eq!(ran.stdout.matches('é').count(), 10000);
        assert!(!ran.stdout.contains('\u{FFFD}'));
        assert_eq!(ran.stderr, "oops\n");
    }
}
