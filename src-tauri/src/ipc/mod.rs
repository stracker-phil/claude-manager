//! The messages a second `claude-manager` process sends the running app, and their answers. The socket
//! itself (binding, serving, forwarding, asking) is Burrow's `ipc`; `instance.rs` and `remote/` use it.

mod protocol;

pub use protocol::{HandlerResult, IpcError, IpcMessage, REQUEST_TIMEOUT, TIMEOUT};

#[cfg(test)]
mod tests;
