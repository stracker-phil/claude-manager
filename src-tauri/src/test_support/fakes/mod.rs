//! Stand-ins for outside sources, used by the tests and by the debug build (ADR 0021, ADR 0022).

mod mcp_list;
mod terminal;

pub use mcp_list::{SlowStandInMcpList, StandInMcpList};
pub use terminal::{LAUNCHES_FILE, RecordingLauncher};
