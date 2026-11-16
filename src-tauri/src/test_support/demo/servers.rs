//! The demo world's MCP servers, read by the seeded `.claude.json` and `.mcp.json` files and by the
//! `claude mcp list` stand-in.

use super::{ACME_DIR, NORTHWIND_DIR};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Stdio {
        command: &'static str,
        args: &'static [&'static str],
    },
    Http {
        url: &'static str,
    },
}

/// A server and the health the stand-in reports for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoServer {
    pub name: &'static str,
    pub transport: Transport,
    pub health: &'static str,
}

const CONNECTED: &str = "✓ Connected";

const DOCS_SEARCH: DemoServer = DemoServer {
    name: "docs-search",
    transport: Transport::Stdio {
        command: "npx",
        args: &["-y", "@example/docs-search-mcp"],
    },
    health: CONNECTED,
};

const ISSUE_TRACKER: DemoServer = DemoServer {
    name: "issue-tracker",
    transport: Transport::Http {
        url: "https://mcp.example.com/issues",
    },
    health: CONNECTED,
};

/// User scope of the Default profile; every profile lists them in the stand-in.
pub const USER_SERVERS: &[DemoServer] = &[DOCS_SEARCH, ISSUE_TRACKER];

/// User scope of the Work profile.
pub const WORK_SERVERS: &[DemoServer] = &[ISSUE_TRACKER];

/// Local scope of acme-api on the Default profile.
pub const ACME_LOCAL_SERVERS: &[DemoServer] = &[DemoServer {
    name: "scratch-db",
    transport: Transport::Stdio {
        command: "npx",
        args: &["-y", "@example/sqlite-mcp", "scratch.db"],
    },
    health: CONNECTED,
}];

/// Each project's `.mcp.json`: `(project folder name, its servers)`.
const PROJECT_SERVERS: &[(&str, &[DemoServer])] = &[
    (
        NORTHWIND_DIR,
        &[DemoServer {
            name: "notes-index",
            transport: Transport::Stdio {
                command: "node",
                args: &["tools/notes-index.js"],
            },
            health: CONNECTED,
        }],
    ),
    (
        ACME_DIR,
        &[
            DemoServer {
                name: "acme-db",
                transport: Transport::Stdio {
                    command: "npx",
                    args: &["-y", "@example/postgres-mcp", "postgres://localhost/acme"],
                },
                health: "✗ Failed to connect",
            },
            DemoServer {
                name: "api-docs",
                transport: Transport::Http {
                    url: "https://docs.example.com/mcp",
                },
                health: CONNECTED,
            },
        ],
    ),
];

/// The servers in the `.mcp.json` of the project in folder `name`.
pub fn project_servers(name: &str) -> &'static [DemoServer] {
    PROJECT_SERVERS
        .iter()
        .find(|(project, _)| *project == name)
        .map_or(&[], |(_, servers)| servers)
}
