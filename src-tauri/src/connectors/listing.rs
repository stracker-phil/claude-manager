//! Reading the text `claude mcp list` prints: one `name: target - ✓ Status` line per server, optionally followed
//! by an issue after `ISSUE_SEPARATOR`. Lines of another shape (the header, notes) are skipped.

use serde::Serialize;

/// The symbols Claude Code puts before a server's status.
const STATUS_SYMBOLS: &[char] = &['✓', '✔', '√', '✗', '✘', '✖', '×', '!', '⏸', '⊘', '-'];
const ISSUE_SEPARATOR: &str = " — ";
const TARGET_SEPARATOR: &str = " - ";

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Transport {
    Stdio,
    Http,
    Sse,
    /// A claude.ai connector: a bare URL.
    Connector,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Health {
    Connected,
    NeedsAuth,
    Failed,
    Pending,
    Disabled,
    Unknown,
}

/// One server as `claude mcp list` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedServer {
    pub name: String,
    /// The URL or command line.
    pub target: String,
    pub transport: Transport,
    pub health: Health,
    /// As Claude Code words it, without the symbol: "Connected", "Needs authentication".
    pub status: String,
    pub issue: Option<String>,
}

/// The servers in `output`, in order.
pub fn parse_mcp_list(output: &str) -> Vec<ListedServer> {
    strip_ansi(output)
        .lines()
        .filter_map(|line| parse_line(line.trim()))
        .collect()
}

fn parse_line(line: &str) -> Option<ListedServer> {
    let (name, rest) = line.split_once(": ")?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    // The target may itself contain " - ", so the status starts at the last separator followed by a symbol.
    let at = rest
        .rmatch_indices(TARGET_SEPARATOR)
        .map(|(index, _)| index)
        .find(|index| is_status(&rest[index + TARGET_SEPARATOR.len()..]))?;
    let target = rest[..at].trim();
    if target.is_empty() {
        return None;
    }
    let reported = &rest[at + TARGET_SEPARATOR.len()..];
    let (with_symbol, issue) = match reported.split_once(ISSUE_SEPARATOR) {
        Some((status, issue)) => (status, Some(issue.trim().to_string())),
        None => (reported, None),
    };
    let status = with_symbol
        .trim_start_matches(STATUS_SYMBOLS)
        .trim()
        .to_string();
    let (target, transport) = transport_of(target);
    Some(ListedServer {
        name: name.to_string(),
        target,
        transport,
        health: health_of(&status),
        status,
        issue,
    })
}

fn is_status(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some(symbol), Some(' ')) if STATUS_SYMBOLS.contains(&symbol)
    ) && !chars.as_str().trim().is_empty()
}

fn transport_of(target: &str) -> (String, Transport) {
    if let Some(url) = target.strip_suffix(" (SSE)") {
        (url.trim().to_string(), Transport::Sse)
    } else if let Some(url) = target.strip_suffix(" (HTTP)") {
        (url.trim().to_string(), Transport::Http)
    } else if (target.starts_with("https://") || target.starts_with("http://"))
        && !target.contains(char::is_whitespace)
    {
        (target.to_string(), Transport::Connector)
    } else {
        (target.to_string(), Transport::Stdio)
    }
}

fn health_of(status: &str) -> Health {
    let status = status.to_lowercase();
    if status.contains("needs authentication") {
        Health::NeedsAuth
    } else if status.contains("connected") && !status.contains("failed to connect") {
        Health::Connected
    } else if status.contains("failed") || status.contains("error") {
        Health::Failed
    } else if status.contains("pending") {
        Health::Pending
    } else if status.contains("disabled") || status.contains("rejected") {
        Health::Disabled
    } else {
        Health::Unknown
    }
}

/// `text` without terminal color codes (`ESC [ … m`).
fn strip_ansi(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for code in chars.by_ref() {
                if code.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            plain.push(c);
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::connectors::McpList;
    use crate::test_support::fakes::StandInMcpList;

    fn server(
        name: &str,
        target: &str,
        transport: Transport,
        health: Health,
        status: &str,
    ) -> ListedServer {
        ListedServer {
            name: name.into(),
            target: target.into(),
            transport,
            health,
            status: status.into(),
            issue: None,
        }
    }

    fn only(line: &str) -> ListedServer {
        let mut servers = parse_mcp_list(line);
        assert_eq!(servers.len(), 1, "{line}");
        servers.remove(0)
    }

    #[test]
    fn the_stand_in_output_parses_into_its_servers() {
        let profile = ClaudePaths::in_world(Path::new("/w")).default_profile();
        let output = StandInMcpList
            .list(&profile, Some(Path::new("/w/projects/acme-api")))
            .unwrap();

        assert_eq!(
            parse_mcp_list(&output),
            vec![
                server(
                    "docs-search",
                    "npx -y @example/docs-search-mcp",
                    Transport::Stdio,
                    Health::Connected,
                    "Connected"
                ),
                server(
                    "issue-tracker",
                    "https://mcp.example.com/issues",
                    Transport::Http,
                    Health::Connected,
                    "Connected"
                ),
                server(
                    "claude.ai Example Calendar",
                    "https://calendar.example.com/mcp",
                    Transport::Http,
                    Health::NeedsAuth,
                    "Needs authentication"
                ),
                server(
                    "claude.ai Example Drive",
                    "https://drive.example.com/mcp",
                    Transport::Connector,
                    Health::Connected,
                    "Connected"
                ),
                ListedServer {
                    issue: Some("The server answered 503".into()),
                    ..server(
                        "claude.ai Example Wiki",
                        "https://wiki.example.com/mcp",
                        Transport::Connector,
                        Health::Failed,
                        "Failed to connect"
                    )
                },
                server(
                    "claude.ai Example Mail",
                    "https://mail.example.com/mcp",
                    Transport::Connector,
                    Health::Pending,
                    "Pending"
                ),
                server(
                    "acme-db",
                    "npx -y @example/postgres-mcp postgres://localhost/acme",
                    Transport::Stdio,
                    Health::Failed,
                    "Failed to connect"
                ),
                server(
                    "api-docs",
                    "https://docs.example.com/mcp",
                    Transport::Http,
                    Health::Connected,
                    "Connected"
                ),
            ]
        );
    }

    #[test]
    fn the_header_blank_lines_and_notes_are_skipped() {
        let output = "Checking MCP server health...\n\
                      \n\
                      Note: servers load lazily\n\
                      docs: npx docs-mcp - ✓ Connected\n\
                      \n";

        assert_eq!(
            parse_mcp_list(output),
            vec![server(
                "docs",
                "npx docs-mcp",
                Transport::Stdio,
                Health::Connected,
                "Connected"
            )]
        );
    }

    #[test]
    fn color_codes_are_stripped() {
        let line = "\u{1b}[1mdocs\u{1b}[0m: npx docs-mcp - \u{1b}[32m✓ Connected\u{1b}[0m";

        assert_eq!(
            only(line),
            server(
                "docs",
                "npx docs-mcp",
                Transport::Stdio,
                Health::Connected,
                "Connected"
            )
        );
    }

    #[test]
    fn a_target_may_contain_the_separator() {
        let found = only("notes: node tool.js --name a - b - ✓ Connected");

        assert_eq!(found.target, "node tool.js --name a - b");
        assert_eq!(found.status, "Connected");
    }

    #[test]
    fn the_transport_comes_from_the_suffix_or_the_shape_of_the_target() {
        for (target, expected_target, expected) in [
            (
                "https://mcp.example.com/sse (SSE)",
                "https://mcp.example.com/sse",
                Transport::Sse,
            ),
            (
                "https://mcp.example.com/mcp (HTTP)",
                "https://mcp.example.com/mcp",
                Transport::Http,
            ),
            (
                "https://connector.example.com/mcp",
                "https://connector.example.com/mcp",
                Transport::Connector,
            ),
            (
                "http://connector.example.com/mcp",
                "http://connector.example.com/mcp",
                Transport::Connector,
            ),
            (
                "npx -y @example/tool",
                "npx -y @example/tool",
                Transport::Stdio,
            ),
            (
                "https://example.com/tool --flag",
                "https://example.com/tool --flag",
                Transport::Stdio,
            ),
        ] {
            let found = only(&format!("demo: {target} - ✓ Connected"));

            assert_eq!(found.target, expected_target, "{target}");
            assert_eq!(found.transport, expected, "{target}");
        }
    }

    #[test]
    fn an_issue_after_the_status_is_split_off() {
        let found = only("demo: npx demo-mcp - ✗ Failed to connect — spawn npx ENOENT");

        assert_eq!(found.status, "Failed to connect");
        assert_eq!(found.health, Health::Failed);
        assert_eq!(found.issue.as_deref(), Some("spawn npx ENOENT"));
    }

    #[test]
    fn the_status_wording_decides_the_health() {
        for (reported, expected_status, expected) in [
            ("✓ Connected", "Connected", Health::Connected),
            ("✗ Failed to connect", "Failed to connect", Health::Failed),
            (
                "✗ Error starting server",
                "Error starting server",
                Health::Failed,
            ),
            (
                "! Needs authentication",
                "Needs authentication",
                Health::NeedsAuth,
            ),
            ("⏸ Pending approval", "Pending approval", Health::Pending),
            ("⊘ Disabled", "Disabled", Health::Disabled),
            (
                "⊘ Rejected by policy",
                "Rejected by policy",
                Health::Disabled,
            ),
            ("✓ Something else", "Something else", Health::Unknown),
        ] {
            let found = only(&format!("demo: npx demo-mcp - {reported}"));

            assert_eq!(found.status, expected_status, "{reported}");
            assert_eq!(found.health, expected, "{reported}");
        }
    }

    #[test]
    fn lines_without_a_name_a_target_or_a_status_are_skipped() {
        for line in [
            ": npx demo-mcp - ✓ Connected",
            "demo:  - ✓ Connected",
            "demo: npx demo-mcp - ✓",
            "demo: npx demo-mcp",
            "demo: npx demo-mcp - Connected",
        ] {
            assert_eq!(parse_mcp_list(line), Vec::new(), "{line}");
        }
    }
}
