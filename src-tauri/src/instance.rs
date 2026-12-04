//! A new process and the running Claude Manager: handing a launch over or taking the instance lock, and
//! asking the running app on behalf of a subcommand (Burrow's `instance` and `ipc`, in Claude Manager's
//! words).

use std::io::Write;
use std::path::Path;

use burrow_core::instance::{self, InstanceLock, Launch, LaunchError, Timeouts};
use burrow_core::ipc;

use crate::ipc::{IpcError, IpcMessage, REQUEST_TIMEOUT, TIMEOUT};
use crate::{cli, fail};

const LOCK_NAME: &str = "claude-manager.lock";
const TIMEOUTS: Timeouts = Timeouts {
    reply: TIMEOUT,
    startup: TIMEOUT,
};

/// Exits when a running instance takes the message; otherwise returns the instance lock, held for the
/// app's lifetime so two launches that both find no listener can't both start. Exits when the lock
/// cannot be taken at all: without it a second process could open and repair the data beside the owner.
pub fn forward_or_lock(config_dir: &Path, socket: &Path, message: &IpcMessage) -> InstanceLock {
    match instance::forward_or_lock(config_dir, LOCK_NAME, socket, message, TIMEOUTS) {
        Ok(Launch::Forwarded) => std::process::exit(0),
        Ok(Launch::Owner(lock)) => lock,
        Err(LaunchError::Rejected) => fail("The running Claude Manager did not accept the request"),
        Err(LaunchError::Unreachable(e)) => {
            fail(&format!("Could not reach the running Claude Manager: {e}"))
        }
        Err(LaunchError::Lock(e)) => fail(&format!("Cannot lock the Claude Manager instance: {e}")),
        Err(LaunchError::NoAnswer) => {
            fail("Another Claude Manager is starting but does not answer")
        }
    }
}

/// Sends a subcommand's message to the running app and prints its answer; returns the exit code, or
/// `None` when nothing listens.
pub fn ask(socket: &Path, message: &IpcMessage, json: bool) -> Option<i32> {
    let outcome =
        match ipc::request::<_, serde_json::Value, IpcError>(socket, message, REQUEST_TIMEOUT) {
            Ok(Some(outcome)) => outcome,
            Ok(None) => return None,
            Err(e) => fail(&request_failure(&e)),
        };
    match outcome {
        Ok(result) => {
            print_result(message, &result, json);
            Some(0)
        }
        Err(error) => {
            print_error(&error, json);
            Some(1)
        }
    }
}

/// Why a request to the running app failed: an answer that is no reply to it comes from an older copy.
pub fn request_failure(e: &std::io::Error) -> String {
    if ipc::is_unusable_reply(e) {
        "The running Claude Manager is older than this command; quit it and start it again".into()
    } else {
        format!("Could not reach the running Claude Manager: {e}")
    }
}

/// Prints a line of the reply; a reader that stopped reading (`| head`) ends the output, not the process.
fn print_line(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn print_error(error: &IpcError, json: bool) {
    if json {
        print_line(&serde_json::to_value(error).unwrap_or_default().to_string());
    } else {
        eprintln!("{}", error.message);
    }
}

fn print_result(message: &IpcMessage, result: &serde_json::Value, json: bool) {
    if json {
        if !result.is_null() {
            print_line(&result.to_string());
        }
        return;
    }
    match cli::reply::render(message, result) {
        Ok(Some(text)) => print_line(&text),
        Ok(None) => {}
        Err(e) => fail(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, BufRead, BufReader};
    use std::os::unix::net::UnixListener;

    #[test]
    fn a_reply_with_another_id_says_the_running_app_is_older() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("s.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            (&stream)
                .write_all(b"{\"id\":\"other\",\"ok\":true,\"result\":null}\n")
                .unwrap();
        });

        let error = ipc::request::<_, serde_json::Value, IpcError>(
            &socket,
            &IpcMessage::Activate { hidden: false },
            TIMEOUT,
        )
        .expect_err("a reply with another id is no reply");
        server.join().unwrap();

        assert_eq!(
            request_failure(&error),
            "The running Claude Manager is older than this command; quit it and start it again"
        );
    }

    #[test]
    fn other_io_errors_say_the_running_app_could_not_be_reached() {
        for error in [
            io::Error::from(io::ErrorKind::ConnectionRefused),
            io::Error::new(io::ErrorKind::InvalidData, "bad"),
        ] {
            assert_eq!(
                request_failure(&error),
                format!("Could not reach the running Claude Manager: {error}"),
                "{error:?}"
            );
        }
    }
}
