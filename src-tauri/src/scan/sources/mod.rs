//! One scanner per source; each takes the target and returns its items and problems.

pub mod connectors;
pub mod local;
pub mod managed;
pub mod memory;
pub mod plugin_info;
pub mod plugins;
pub mod project;
pub mod synced;
#[cfg(test)]
pub mod test_world;
pub mod user;
