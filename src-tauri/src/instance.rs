//! A new process and the running Claude Manager: handing a launch over or taking the instance lock, and
//! asking the running app on behalf of a subcommand (Burrow's `instance` and `cli`).

use std::path::Path;

use burrow_core::cli::{fail, launch_failure};
use burrow_core::instance::{self, InstanceLock, Launch, Timeouts};

use crate::cli::{self, APP};
use crate::ipc::{IpcError, IpcMessage, REQUEST_TIMEOUT, TIMEOUT};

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
        Err(e) => fail(&launch_failure(&e, APP)),
    }
}

/// Sends a subcommand's message to the running app and prints its answer; returns the exit code, or
/// `None` when nothing listens.
pub fn ask(socket: &Path, message: &IpcMessage, json: bool) -> Option<i32> {
    burrow_core::cli::ask::<_, IpcError>(socket, message, json, REQUEST_TIMEOUT, cli::reply::render)
        .unwrap_or_else(|e| fail(&e.sentence(APP)))
}
