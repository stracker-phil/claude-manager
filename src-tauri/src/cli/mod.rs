//! The `claude-manager` command line. Without a subcommand it starts the app (or activates the running one);
//! a subcommand asks the running app over the socket (`remote::handle`) and prints its answer (`reply`).

pub mod reply;
pub mod report;
mod text;
mod values;

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::ipc::IpcMessage;
use crate::store::ui::SidebarMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl From<LogLevel> for log::LevelFilter {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Error => log::LevelFilter::Error,
            LogLevel::Warn => log::LevelFilter::Warn,
            LogLevel::Info => log::LevelFilter::Info,
            LogLevel::Debug => log::LevelFilter::Debug,
            LogLevel::Trace => log::LevelFilter::Trace,
        }
    }
}

const EXAMPLES: &str = "Examples:
  claude-manager                          start Claude Manager or bring it to the front
  claude-manager --hidden                 start Claude Manager without showing its window
  claude-manager open .                   open this folder as the project
  claude-manager open ~/work/shop --profile ~/.claude-work
                                          open a project in another profile
  claude-manager types skill              the skills and what each costs
  claude-manager sources user --json      the user's items, as JSON
  claude-manager files review             the files whose name or path matches \"review\"
  claude-manager item mcp docs-search     select an MCP server in the window
  claude-manager item skill code-review --edit
                                          select a skill and open the editor
  claude-manager file ./CLAUDE.md         select a file in Files mode
  claude-manager session                  what a new session starts with
  claude-manager environment              totals, what is worth a look, the breakdown
  claude-manager launch                   open Claude Code in a terminal
  claude-manager commands                 every command id with its key and title
  claude-manager command page:view.files  run a command, as its menu item does
  claude-manager command app:settings: shortcuts
                                          a command of a family, with its argument
  claude-manager status --json            whether it runs, as JSON";

#[derive(Parser, Debug)]
#[command(
    name = "claude-manager",
    version,
    about = "See and shape what Claude Code loads into a session, and what it costs",
    disable_help_subcommand = true,
    after_help = EXAMPLES
)]
struct Cli {
    /// Start without showing the window; a running instance stays as it is
    #[arg(long)]
    hidden: bool,
    /// Log level for this run
    #[arg(long, value_enum)]
    log_level: Option<LogLevel>,
    /// Print replies as JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Whether the app runs, its version and whether its window shows
    Status,
    /// Show the window without bringing the app to the front; starts the app when it isn't running
    Show,
    /// Show the window and bring the app to the front; starts the app when it isn't running
    Focus,
    /// Quit the running app
    Quit,
    /// Open a folder as the project, optionally in another profile, and bring the window to the front; starts
    /// the app when it isn't running
    Open {
        /// The project folder (default: the open project stays)
        #[arg(value_parser = values::folder)]
        folder: Option<PathBuf>,
        /// The profile's config folder, as CLAUDE_CONFIG_DIR names it (default: the open profile stays)
        #[arg(long, value_parser = values::folder)]
        profile: Option<PathBuf>,
    },
    /// List the open environment's items by source with their every-session cost
    Sources {
        /// A source (user, project, a plugin's name) or words to search for
        filter: Vec<String>,
    },
    /// List the open environment's items by type with their every-session cost
    Types {
        /// A type (skill, agent, mcp, …) or words to search for
        filter: Vec<String>,
    },
    /// List the open environment's files by location with their every-session cost
    Files {
        /// A location or words to search for
        filter: Vec<String>,
    },
    /// Select an item in the window and print its detail
    Item {
        /// Its type: claude-md, rule, skill, agent, command, hook, mcp-server, output-style, settings, memory, or
        /// an alias (mcp, server, subagent, style, note, …)
        #[arg(value_parser = values::item_type)]
        item_type: String,
        /// Its name or slug
        #[arg(required = true, num_args = 1..)]
        name: Vec<String>,
        /// Also open the editor
        #[arg(long)]
        edit: bool,
    },
    /// Select a file in Files mode and print its detail
    File {
        /// The file
        #[arg(value_parser = values::path)]
        path: PathBuf,
    },
    /// What a new session starts with, block by block, and what it costs
    Session,
    /// The open environment's totals, what is worth a look and where the tokens go
    Environment,
    /// Open Claude Code in a terminal, in the open project and profile
    Launch,
    /// List every command the app can run now: its id, key, title and whether it is available
    Commands,
    /// Run a command by its id, as its menu item does (see `claude-manager commands`)
    #[command(name = "command")]
    Run {
        /// The command's id, or a family's prefix (`app:settings:`)
        id: String,
        /// The family's argument, appended to the id (`shortcuts`)
        arg: Option<String>,
    },
    /// Run JavaScript in a window of the running debug app (scripts/dev)
    #[cfg(debug_assertions)]
    Eval {
        /// The script; a first line `@<label>` targets another window
        js: String,
    },
    /// Developer tools of the debug build
    #[cfg(debug_assertions)]
    #[command(subcommand)]
    Dev(DevCommand),
}

#[cfg(debug_assertions)]
#[derive(Subcommand, Debug)]
enum DevCommand {
    /// Replace the demo world with a fresh one and reset the recent projects
    Seed {
        /// Confirm that the demo world is replaced
        #[arg(long)]
        yes: bool,
    },
    /// Write a PNG of a window's web view, drawn while the window stays in the background
    Snapshot {
        /// Where to write the PNG
        #[arg(value_parser = values::path)]
        path: PathBuf,
        /// The window's label (default: the main window)
        #[arg(long)]
        window: Option<String>,
    },
}

/// A message for the running app and how to print its reply.
#[derive(Debug, PartialEq)]
pub struct CliRequest {
    pub message: IpcMessage,
    pub json: bool,
}

#[derive(Debug, PartialEq)]
pub enum CliOutcome {
    /// Start the app, or hand the launch to the running one.
    Run {
        hidden: bool,
        log_level: Option<LogLevel>,
    },
    /// `--help`, `--version` or a usage error: print `message` and exit with `code` (0 or 2).
    Exit { message: String, code: i32 },
    /// A subcommand the running app answers; it never starts the app.
    Ask(CliRequest),
    /// A subcommand the running app answers, or the app starts with it (`show`, `focus`, `open`).
    Remote(CliRequest),
}

/// Parses the full argv (including the program name).
pub fn parse<I, S>(args: I) -> CliOutcome
where
    I: IntoIterator<Item = S>,
    S: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            return CliOutcome::Exit {
                message: e.render().to_string(),
                code: e.exit_code(),
            };
        }
    };
    let Some(command) = cli.command else {
        return CliOutcome::Run {
            hidden: cli.hidden,
            log_level: cli.log_level,
        };
    };
    let starts_app = matches!(
        command,
        Command::Show | Command::Focus | Command::Open { .. }
    );
    let request = CliRequest {
        message: message(command),
        json: cli.json,
    };
    if starts_app {
        CliOutcome::Remote(request)
    } else {
        CliOutcome::Ask(request)
    }
}

fn message(command: Command) -> IpcMessage {
    match command {
        Command::Status => IpcMessage::Status,
        Command::Show => IpcMessage::Show { focus: false },
        Command::Focus => IpcMessage::Activate { hidden: false },
        Command::Quit => IpcMessage::Quit,
        Command::Open { folder, profile } => IpcMessage::Open {
            project: folder,
            profile,
        },
        Command::Sources { filter } => list(SidebarMode::Sources, filter),
        Command::Types { filter } => list(SidebarMode::Types, filter),
        Command::Files { filter } => list(SidebarMode::Files, filter),
        Command::Item {
            item_type,
            name,
            edit,
        } => IpcMessage::Item {
            item_type,
            name: name.join(" "),
            edit,
        },
        Command::File { path } => IpcMessage::File { path },
        Command::Session => IpcMessage::Session,
        Command::Environment => IpcMessage::Environment,
        Command::Launch => IpcMessage::Launch,
        Command::Commands => IpcMessage::Commands,
        Command::Run { id, arg } => IpcMessage::RunCommand {
            id: id + arg.as_deref().unwrap_or_default(),
        },
        #[cfg(debug_assertions)]
        Command::Eval { js } => IpcMessage::Eval { js },
        #[cfg(debug_assertions)]
        Command::Dev(DevCommand::Seed { yes }) => IpcMessage::DevSeed { yes },
        #[cfg(debug_assertions)]
        Command::Dev(DevCommand::Snapshot { path, window }) => {
            IpcMessage::DevSnapshot { path, window }
        }
    }
}

fn list(mode: SidebarMode, filter: Vec<String>) -> IpcMessage {
    IpcMessage::List {
        mode,
        filter: values::words(filter),
    }
}

#[cfg(test)]
mod tests;
