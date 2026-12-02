//! Every action is a command with an id (ADR 0008). Menus, the page's shortcuts, the palette, the CLI and links
//! run commands by id, so callers never import the features; each feature registers its commands here. The bus
//! is Burrow's `bus`; `app.rs` fits it to the app.

pub mod app;
mod commands;

pub use app::{Bus, new, spawn};
pub use commands::register;
