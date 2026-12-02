//! Every event the backend emits to the page, with its payload type.

/// A `launch::LaunchEvent`, held until the page calls `launch_listen`.
pub const LAUNCH_EVENT: &str = "launch";
/// No payload; the hidden main window was shown again.
pub const WINDOW_OPENED_EVENT: &str = "window_opened";
/// The id of a page command (`page:<id>` without the prefix) for the main window to run.
pub const PAGE_COMMAND_EVENT: &str = "page_command";
/// The settings page or row (an unknown id shows the first page) for the Settings window to show.
pub const OPEN_SETTINGS_EVENT: &str = "open_settings";
/// No payload; the settings changed (`["settings"]`, the menu's keys).
pub const SETTINGS_CHANGED_EVENT: &str = "settings_changed";
/// What changed (`environment::lifecycle::EnvironmentChange`): `selection` (another profile or project), `files`
/// (Claude Code's files changed outside the app), `reload` or `applied` (a reviewed change was written).
pub const ENVIRONMENT_CHANGED_EVENT: &str = "environment_changed";
/// No payload; the session preview's switches changed (`preview::commands`).
pub const PREVIEW_CHANGED_EVENT: &str = "preview_changed";
/// No payload; an applied change was recorded in the history, or the history was cleared.
pub const HISTORY_CHANGED_EVENT: &str = "history_changed";
/// What went wrong: a change was applied but couldn't be recorded in the history.
pub const HISTORY_FAILED_EVENT: &str = "history_failed";
/// How a launch of Claude Code went (`terminal::commands::LaunchOutcome`), for the main window's toast.
pub const CLAUDE_LAUNCHED_EVENT: &str = "claude_launched";
