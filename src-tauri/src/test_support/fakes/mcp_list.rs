//! A stand-in for `claude mcp list`: the demo world's connectors in the real command's format, the user's
//! servers and the claude.ai connectors (connected, needing sign-in, failed, pending) on every profile, plus the
//! project's servers in a demo project.

use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::claude_paths::Profile;
use crate::connectors::McpList;
use crate::error::AppResult;
use crate::test_support::demo::{DemoServer, Transport, USER_SERVERS, project_servers};

const HEADER: &str = "Checking MCP server health...\n\n";

const CLAUDE_AI_CONNECTORS: &[&str] = &[
    "claude.ai Example Calendar: https://calendar.example.com/mcp (HTTP) - ! Needs authentication",
    "claude.ai Example Drive: https://drive.example.com/mcp - ✓ Connected",
    "claude.ai Example Wiki: https://wiki.example.com/mcp - ✗ Failed to connect — The server answered 503",
    "claude.ai Example Mail: https://mail.example.com/mcp - ⏸ Pending",
];

#[derive(Default)]
pub struct StandInMcpList;

impl McpList for StandInMcpList {
    fn list(&self, _profile: &Profile, project: Option<&Path>) -> AppResult<String> {
        let project_servers = project
            .and_then(Path::file_name)
            .map_or(&[][..], |name| project_servers(&name.to_string_lossy()));
        let user = USER_SERVERS.iter().map(line);
        let project = project_servers.iter().map(line);
        let lines: Vec<String> = user
            .chain(CLAUDE_AI_CONNECTORS.iter().map(|line| line.to_string()))
            .chain(project)
            .collect();
        Ok(format!("{HEADER}{}\n", lines.join("\n")))
    }
}

/// The stand-in, answering only after `delay`, the way the real command health-checks every server.
pub struct SlowStandInMcpList {
    pub delay: Duration,
}

impl McpList for SlowStandInMcpList {
    fn list(&self, profile: &Profile, project: Option<&Path>) -> AppResult<String> {
        thread::sleep(self.delay);
        StandInMcpList.list(profile, project)
    }
}

/// `server` the way `claude mcp list` prints it.
fn line(server: &DemoServer) -> String {
    let target = match server.transport {
        Transport::Stdio { command, args } => [command]
            .iter()
            .chain(args)
            .copied()
            .collect::<Vec<_>>()
            .join(" "),
        Transport::Http { url } => format!("{url} (HTTP)"),
    };
    format!("{}: {target} - {}", server.name, server.health)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_paths::ClaudePaths;

    fn list(project: Option<&str>) -> String {
        let profile = ClaudePaths::in_world(Path::new("/w")).default_profile();
        StandInMcpList
            .list(&profile, project.map(Path::new))
            .unwrap()
    }

    const USER_LINES: [&str; 6] = [
        "docs-search: npx -y @example/docs-search-mcp - ✓ Connected",
        "issue-tracker: https://mcp.example.com/issues (HTTP) - ✓ Connected",
        "claude.ai Example Calendar: https://calendar.example.com/mcp (HTTP) - ! Needs authentication",
        "claude.ai Example Drive: https://drive.example.com/mcp - ✓ Connected",
        "claude.ai Example Wiki: https://wiki.example.com/mcp - ✗ Failed to connect — The server answered 503",
        "claude.ai Example Mail: https://mail.example.com/mcp - ⏸ Pending",
    ];

    fn with_user_lines(project_lines: &[&str]) -> String {
        let all: Vec<&str> = USER_LINES
            .iter()
            .chain(project_lines.iter())
            .copied()
            .collect();
        format!("Checking MCP server health...\n\n{}\n", all.join("\n"))
    }

    #[test]
    fn without_a_project_only_the_user_lines_are_listed() {
        assert_eq!(list(None), with_user_lines(&[]));
    }

    #[test]
    fn northwind_adds_its_project_server_after_the_user_lines() {
        assert_eq!(
            list(Some("/w/projects/northwind-notes")),
            with_user_lines(&["notes-index: node tools/notes-index.js - ✓ Connected"])
        );
    }

    #[test]
    fn acme_adds_its_two_project_servers_after_the_user_lines() {
        assert_eq!(
            list(Some("/w/projects/acme-api")),
            with_user_lines(&[
                "acme-db: npx -y @example/postgres-mcp postgres://localhost/acme - ✗ Failed to connect",
                "api-docs: https://docs.example.com/mcp (HTTP) - ✓ Connected",
            ])
        );
    }

    #[test]
    fn any_other_project_gets_the_user_lines_alone() {
        for project in [
            "/w/projects/other-app",
            "/elsewhere/northwind-notes-fork",
            "/",
        ] {
            assert_eq!(list(Some(project)), with_user_lines(&[]), "{project}");
        }
    }

    #[test]
    fn the_slow_stand_in_answers_the_same_text_as_the_stand_in() {
        let profile = ClaudePaths::in_world(Path::new("/w")).default_profile();
        let slow = SlowStandInMcpList {
            delay: Duration::ZERO,
        };

        for project in [
            None,
            Some("/w/projects/northwind-notes"),
            Some("/w/projects/acme-api"),
        ] {
            let project = project.map(Path::new);
            assert_eq!(
                slow.list(&profile, project).unwrap(),
                StandInMcpList.list(&profile, project).unwrap(),
                "{project:?}"
            );
        }
    }

    #[test]
    fn a_project_is_recognized_by_its_folder_name_wherever_it_lives() {
        assert_eq!(
            list(Some("/anywhere/acme-api")),
            list(Some("/w/projects/acme-api"))
        );
    }
}
