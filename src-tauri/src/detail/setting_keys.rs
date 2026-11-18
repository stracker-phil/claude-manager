//! The settings keys the readable settings know: each with its label and what it does, in the order a group shows
//! them.

/// A known key: `(key, label, what it does)`.
pub type KnownKey = (&'static str, &'static str, &'static str);

/// The keys General shows first, in this order.
pub const GENERAL: &[KnownKey] = &[
    (
        "model",
        "Model",
        "The model new sessions start with, until you pick another with /model",
    ),
    (
        "outputStyle",
        "Output style",
        "The output style that shapes how Claude answers",
    ),
    ("language", "Language", "The language Claude answers in"),
    (
        "apiKeyHelper",
        "API key helper",
        "A script that prints the API key Claude Code sends",
    ),
    (
        "cleanupPeriodDays",
        "Keep transcripts (days)",
        "How long Claude Code keeps session transcripts before it deletes them",
    ),
    (
        "includeCoAuthoredBy",
        "Co-authored-by line",
        "Whether commits and pull requests Claude makes name it as co-author",
    ),
    (
        "alwaysThinkingEnabled",
        "Always think",
        "Whether Claude thinks before it answers, in every session",
    ),
];

pub const PERMISSIONS: &[KnownKey] = &[
    ("allow", "Allow", "Tool uses Claude runs without asking"),
    ("ask", "Ask", "Tool uses Claude asks you about first"),
    ("deny", "Deny", "Tool uses Claude never runs"),
    (
        "defaultMode",
        "Default mode",
        "The permission mode new sessions start in",
    ),
    (
        "additionalDirectories",
        "More folders",
        "Folders outside the project Claude may work in",
    ),
];

/// The MCP keys of a settings file; `mcpServers` (managed MCP files) is listed per server.
pub const MCP: &[KnownKey] = &[
    (
        "enableAllProjectMcpServers",
        "Approve all project servers",
        "Starts every server of the project’s .mcp.json without asking",
    ),
    (
        "enabledMcpjsonServers",
        "Approved project servers",
        "Servers of the project’s .mcp.json you approved",
    ),
    (
        "disabledMcpjsonServers",
        "Turned down project servers",
        "Servers of the project’s .mcp.json you turned down",
    ),
    (
        "allowedMcpServers",
        "Allowed servers",
        "The only MCP servers your organization lets you use",
    ),
    (
        "deniedMcpServers",
        "Denied servers",
        "MCP servers your organization blocks",
    ),
];

/// What some keys under Other do; the rest show without a description.
pub const OTHER: &[(&str, &str)] = &[
    ("statusLine", "What Claude Code shows in its status line"),
    ("disableAllHooks", "Turns off every hook"),
    ("forceLoginMethod", "The only way you may sign in"),
    (
        "companyAnnouncements",
        "Messages your organization shows when Claude Code starts",
    ),
    ("spinnerTipsEnabled", "Whether tips show while Claude works"),
    ("autoUpdates", "Whether Claude Code updates itself"),
];

/// What the Environment group holds.
pub const ENV: &str = "Environment variables every session gets";
/// What the Plugins group's rows hold.
pub const PLUGINS_ON: &str = "Plugins this file turns on";
pub const PLUGINS_OFF: &str = "Plugins this file turns off";

/// What a key under Other does, when the app knows it.
pub fn other_description(key: &str) -> Option<&'static str> {
    OTHER
        .iter()
        .find(|(known, _)| *known == key)
        .map(|(_, description)| *description)
}

/// When a hook event fires; the context events add the hook's output to the context.
pub fn hook_event(event: &str) -> Option<&'static str> {
    Some(match event {
        "SessionStart" => "When a session starts or resumes; its output joins the context",
        "UserPromptSubmit" => "When you send a prompt; its output joins the context",
        "PreToolUse" => "Before Claude uses a tool; it can block the use",
        "PostToolUse" => "After Claude used a tool; its output joins the context",
        "SubagentStart" => "When an agent starts; its output joins the context",
        "SubagentStop" => "When an agent finishes",
        "Stop" => "When Claude finishes its answer",
        "Notification" => "When Claude Code notifies you",
        "PreCompact" => "Before Claude Code compacts the conversation",
        "SessionEnd" => "When a session ends",
        _ => return None,
    })
}

/// What a policy file's restriction says.
pub const ALLOWED: &str = "Allowed";
pub const BLOCKED: &str = "Blocked";
