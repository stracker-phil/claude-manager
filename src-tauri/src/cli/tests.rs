//! The command line's parsing: which words become which request, and how replies print.
use super::*;

fn parse_args(args: &[&str]) -> CliOutcome {
    parse(std::iter::once("claude-manager").chain(args.iter().copied()))
}

fn ask(message: IpcMessage, json: bool) -> CliOutcome {
    CliOutcome::Ask(CliRequest { message, json })
}

fn remote(message: IpcMessage, json: bool) -> CliOutcome {
    CliOutcome::Remote(CliRequest { message, json })
}

fn exit_code(outcome: CliOutcome) -> i32 {
    match outcome {
        CliOutcome::Exit { code, .. } => code,
        other => panic!("expected an exit, got {other:?}"),
    }
}

#[test]
fn no_arguments_start_the_app_visibly_with_the_default_log_level() {
    assert_eq!(
        parse_args(&[]),
        CliOutcome::Run {
            hidden: false,
            log_level: None
        }
    );
}

#[test]
fn hidden_starts_the_app_without_a_window() {
    assert_eq!(
        parse_args(&["--hidden"]),
        CliOutcome::Run {
            hidden: true,
            log_level: None
        }
    );
}

#[test]
fn every_log_level_is_accepted() {
    for (word, level) in [
        ("error", LogLevel::Error),
        ("warn", LogLevel::Warn),
        ("info", LogLevel::Info),
        ("debug", LogLevel::Debug),
        ("trace", LogLevel::Trace),
    ] {
        assert_eq!(
            parse_args(&["--log-level", word]),
            CliOutcome::Run {
                hidden: false,
                log_level: Some(level)
            },
            "{word}"
        );
    }
}

#[test]
fn hidden_and_log_level_combine() {
    assert_eq!(
        parse_args(&["--hidden", "--log-level", "debug"]),
        CliOutcome::Run {
            hidden: true,
            log_level: Some(LogLevel::Debug)
        }
    );
}

#[test]
fn an_unknown_log_level_is_a_usage_error() {
    assert_eq!(exit_code(parse_args(&["--log-level", "loud"])), 2);
}

#[test]
fn log_levels_map_to_log_filters() {
    for (level, filter) in [
        (LogLevel::Error, log::LevelFilter::Error),
        (LogLevel::Warn, log::LevelFilter::Warn),
        (LogLevel::Info, log::LevelFilter::Info),
        (LogLevel::Debug, log::LevelFilter::Debug),
        (LogLevel::Trace, log::LevelFilter::Trace),
    ] {
        assert_eq!(log::LevelFilter::from(level), filter, "{level:?}");
    }
    assert_eq!(LogLevel::default(), LogLevel::Info);
}

#[test]
fn version_prints_the_name_and_version_and_exits_cleanly() {
    match parse_args(&["--version"]) {
        CliOutcome::Exit { message, code } => {
            assert_eq!(code, 0);
            assert_eq!(
                message.trim_end(),
                format!("claude-manager {}", env!("CARGO_PKG_VERSION"))
            );
        }
        other => panic!("expected an exit, got {other:?}"),
    }
}

#[test]
fn help_exits_cleanly_and_lists_the_subcommands() {
    match parse_args(&["--help"]) {
        CliOutcome::Exit { message, code } => {
            assert_eq!(code, 0);
            for word in [
                "status",
                "show",
                "focus",
                "quit",
                "open",
                "sources",
                "types",
                "files",
                "item",
                "file",
                "session",
                "environment",
                "launch",
                "--hidden",
                "--json",
            ] {
                assert!(message.contains(word), "{word}");
            }
        }
        other => panic!("expected an exit, got {other:?}"),
    }
}

#[test]
fn unknown_subcommands_and_flags_are_usage_errors() {
    for args in [
        &["frobnicate"][..],
        &["--frobnicate"],
        &["status", "--nope"],
    ] {
        assert_eq!(exit_code(parse_args(args)), 2, "{args:?}");
    }
}

#[test]
fn status_and_quit_ask_the_running_app_only() {
    for (word, message) in [("status", IpcMessage::Status), ("quit", IpcMessage::Quit)] {
        assert_eq!(parse_args(&[word]), ask(message, false), "{word}");
    }
}

#[test]
fn show_and_focus_may_start_the_app() {
    assert_eq!(
        parse_args(&["show"]),
        remote(IpcMessage::Show { focus: false }, false)
    );
    assert_eq!(
        parse_args(&["focus"]),
        remote(IpcMessage::Activate { hidden: false }, false)
    );
}

#[test]
fn json_is_accepted_before_or_after_the_subcommand() {
    for args in [&["status", "--json"][..], &["--json", "status"]] {
        assert_eq!(parse_args(args), ask(IpcMessage::Status, true), "{args:?}");
    }
    assert_eq!(
        parse_args(&["focus", "--json"]),
        remote(IpcMessage::Activate { hidden: false }, true)
    );
}

#[test]
fn hidden_and_log_level_do_not_change_what_a_subcommand_asks() {
    assert_eq!(
        parse_args(&["--hidden", "--log-level", "debug", "status"]),
        ask(IpcMessage::Status, false)
    );
}

#[cfg(debug_assertions)]
#[test]
fn eval_asks_the_running_app_to_run_the_script() {
    assert_eq!(
        parse_args(&["eval", "1 + 1"]),
        ask(IpcMessage::Eval { js: "1 + 1".into() }, false)
    );
    assert_eq!(
        parse_args(&["eval", "1 + 1", "--json"]),
        ask(IpcMessage::Eval { js: "1 + 1".into() }, true)
    );
}

#[cfg(debug_assertions)]
#[test]
fn eval_without_a_script_is_a_usage_error() {
    assert_eq!(exit_code(parse_args(&["eval"])), 2);
}

#[cfg(debug_assertions)]
#[test]
fn dev_seed_asks_the_running_app_and_only_confirms_with_yes() {
    assert_eq!(
        parse_args(&["dev", "seed"]),
        ask(IpcMessage::DevSeed { yes: false }, false)
    );
    assert_eq!(
        parse_args(&["dev", "seed", "--yes"]),
        ask(IpcMessage::DevSeed { yes: true }, false)
    );
    assert_eq!(
        parse_args(&["dev", "seed", "--yes", "--json"]),
        ask(IpcMessage::DevSeed { yes: true }, true)
    );
}

#[cfg(debug_assertions)]
#[test]
fn dev_without_a_subcommand_or_with_an_unknown_one_is_a_usage_error() {
    for args in [&["dev"][..], &["dev", "wipe"], &["dev", "seed", "--maybe"]] {
        assert_eq!(exit_code(parse_args(args)), 2, "{args:?}");
    }
}

#[cfg(debug_assertions)]
#[test]
fn the_dev_seed_reply_renders_as_its_text() {
    for yes in [false, true] {
        let text = "Seeded the demo world";
        assert_eq!(
            reply::render(&IpcMessage::DevSeed { yes }, &serde_json::json!(text)),
            Ok(Some(text.to_string())),
            "{yes}"
        );
    }
}

#[cfg(debug_assertions)]
#[test]
fn dev_snapshot_asks_the_running_app_to_write_the_png() {
    assert_eq!(
        parse_args(&["dev", "snapshot", "/w/shots/shot.png"]),
        ask(
            IpcMessage::DevSnapshot {
                path: PathBuf::from("/w/shots/shot.png"),
                window: None
            },
            false
        )
    );
    assert_eq!(
        parse_args(&[
            "dev",
            "snapshot",
            "/w/shots/shot.png",
            "--window",
            "settings"
        ]),
        ask(
            IpcMessage::DevSnapshot {
                path: PathBuf::from("/w/shots/shot.png"),
                window: Some("settings".into())
            },
            false
        )
    );
}

#[cfg(debug_assertions)]
#[test]
fn dev_snapshot_makes_a_relative_path_absolute_against_the_working_directory() {
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(
        parse_args(&["dev", "snapshot", "shot.png"]),
        ask(
            IpcMessage::DevSnapshot {
                path: cwd.join("shot.png"),
                window: None
            },
            false
        )
    );
}

#[cfg(debug_assertions)]
#[test]
fn dev_snapshot_without_a_path_is_a_usage_error() {
    assert_eq!(exit_code(parse_args(&["dev", "snapshot"])), 2);
    assert_eq!(
        exit_code(parse_args(&["dev", "snapshot", "--window", "settings"])),
        2
    );
}

#[cfg(debug_assertions)]
#[test]
fn the_dev_snapshot_reply_renders_as_the_written_path() {
    let message = IpcMessage::DevSnapshot {
        path: PathBuf::from("/x.png"),
        window: None,
    };
    assert_eq!(
        reply::render(&message, &serde_json::json!("/x.png")),
        Ok(Some("/x.png".to_string()))
    );
}

#[cfg(debug_assertions)]
#[test]
fn a_dev_seed_reply_that_is_not_text_is_an_error() {
    let err = reply::render(
        &IpcMessage::DevSeed { yes: true },
        &serde_json::json!({ "a": 1 }),
    )
    .unwrap_err();
    assert!(
        err.starts_with("The running Claude Manager sent an unexpected reply: "),
        "{err}"
    );
}

#[test]
fn status_renders_version_and_window_state() {
    for (visible, text) in [
        (true, "Claude Manager 1.2.3\nwindow: visible"),
        (false, "Claude Manager 1.2.3\nwindow: hidden"),
    ] {
        let reply = serde_json::json!({ "version": "1.2.3", "windowVisible": visible });
        assert_eq!(
            reply::render(&IpcMessage::Status, &reply),
            Ok(Some(text.to_string())),
            "{visible}"
        );
    }
}

#[test]
fn subcommands_without_output_render_nothing() {
    for message in [
        IpcMessage::Show { focus: false },
        IpcMessage::Activate { hidden: false },
        IpcMessage::Quit,
    ] {
        assert_eq!(
            reply::render(&message, &serde_json::Value::Null),
            Ok(None),
            "{message:?}"
        );
    }
}

#[test]
fn an_unexpected_status_reply_is_an_error() {
    let err = reply::render(&IpcMessage::Status, &serde_json::json!({ "version": 3 })).unwrap_err();
    assert!(
        err.starts_with("The running Claude Manager sent an unexpected reply: "),
        "{err}"
    );
}

fn path_arg(path: &std::path::Path) -> &str {
    path.to_str().unwrap()
}

fn open(project: Option<PathBuf>, profile: Option<PathBuf>) -> IpcMessage {
    IpcMessage::Open { project, profile }
}

fn exit_message(outcome: CliOutcome) -> String {
    match outcome {
        CliOutcome::Exit { message, code } => {
            assert_eq!(code, 2);
            message
        }
        other => panic!("expected an exit, got {other:?}"),
    }
}

#[test]
fn open_with_a_folder_may_start_the_app_and_sends_the_absolute_folder() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(
        parse_args(&["open", path_arg(dir.path())]),
        remote(open(Some(dir.path().to_path_buf()), None), false)
    );
    assert_eq!(
        parse_args(&["open", path_arg(dir.path()), "--json"]),
        remote(open(Some(dir.path().to_path_buf()), None), true)
    );
}

#[test]
fn open_resolves_relative_folders_against_the_working_directory() {
    let cwd = std::env::current_dir().unwrap();

    for arg in [".", "./", "src/..", "./src/../."] {
        assert_eq!(
            parse_args(&["open", arg]),
            remote(open(Some(cwd.clone()), None), false),
            "{arg}"
        );
    }
    assert_eq!(
        parse_args(&["open", "src"]),
        remote(open(Some(cwd.join("src")), None), false)
    );
}

#[test]
fn open_folds_parent_references_away() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("shop")).unwrap();
    let roundabout = dir.path().join("elsewhere/../shop");

    assert_eq!(
        parse_args(&["open", path_arg(&roundabout)]),
        remote(open(Some(dir.path().join("shop")), None), false)
    );
}

#[test]
fn open_with_only_a_profile_keeps_the_open_project() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(
        parse_args(&["open", "--profile", path_arg(dir.path())]),
        remote(open(None, Some(dir.path().to_path_buf())), false)
    );
}

#[test]
fn open_takes_a_folder_and_a_profile_together() {
    let project = tempfile::tempdir().unwrap();
    let profile = tempfile::tempdir().unwrap();

    assert_eq!(
        parse_args(&[
            "open",
            path_arg(project.path()),
            "--profile",
            path_arg(profile.path())
        ]),
        remote(
            open(
                Some(project.path().to_path_buf()),
                Some(profile.path().to_path_buf())
            ),
            false
        )
    );
}

#[test]
fn open_without_arguments_keeps_both() {
    assert_eq!(parse_args(&["open"]), remote(open(None, None), false));
}

#[test]
fn open_with_a_missing_folder_or_profile_is_a_usage_error_naming_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nowhere");

    for args in [
        vec!["open", path_arg(&missing)],
        vec!["open", "--profile", path_arg(&missing)],
    ] {
        let message = exit_message(parse_args(&args));
        assert!(
            message.contains(&format!("no folder at {}", missing.display())),
            "{args:?}: {message}"
        );
    }
}

#[test]
fn open_with_a_file_instead_of_a_folder_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notes.md");
    std::fs::write(&file, "x").unwrap();

    let message = exit_message(parse_args(&["open", path_arg(&file)]));

    assert!(
        message.contains(&format!("no folder at {}", file.display())),
        "{message}"
    );
}

#[test]
fn listing_subcommands_without_a_filter_list_everything_in_their_mode() {
    for (word, mode) in [
        ("sources", SidebarMode::Sources),
        ("types", SidebarMode::Types),
        ("files", SidebarMode::Files),
    ] {
        assert_eq!(
            parse_args(&[word]),
            ask(IpcMessage::List { mode, filter: None }, false),
            "{word}"
        );
    }
}

#[test]
fn listing_subcommands_join_several_words_into_one_filter() {
    for (args, mode, filter) in [
        (&["types", "skill"][..], SidebarMode::Types, "skill"),
        (&["sources", "user"], SidebarMode::Sources, "user"),
        (
            &["files", "review", "notes"],
            SidebarMode::Files,
            "review notes",
        ),
        (&["files", "  padded  "], SidebarMode::Files, "padded"),
    ] {
        assert_eq!(
            parse_args(args),
            ask(
                IpcMessage::List {
                    mode,
                    filter: Some(filter.into())
                },
                false
            ),
            "{args:?}"
        );
    }
}

#[test]
fn a_whitespace_only_filter_is_no_filter() {
    for args in [&["types", " "][..], &["sources", "", "  "]] {
        assert_eq!(
            parse_args(args),
            ask(
                IpcMessage::List {
                    mode: if args[0] == "types" {
                        SidebarMode::Types
                    } else {
                        SidebarMode::Sources
                    },
                    filter: None
                },
                false
            ),
            "{args:?}"
        );
    }
}

#[test]
fn listing_subcommands_accept_json_before_or_after() {
    for args in [&["types", "--json"][..], &["--json", "types"]] {
        assert_eq!(
            parse_args(args),
            ask(
                IpcMessage::List {
                    mode: SidebarMode::Types,
                    filter: None
                },
                true
            ),
            "{args:?}"
        );
    }
}

fn item(item_type: &str, name: &str, edit: bool) -> IpcMessage {
    IpcMessage::Item {
        item_type: item_type.into(),
        name: name.into(),
        edit,
    }
}

#[test]
fn item_type_names_and_aliases_map_to_the_type_id_in_any_case() {
    for (word, id) in [
        ("skill", "skill"),
        ("Skill", "skill"),
        ("rule", "rule"),
        ("agent", "agent"),
        ("subagent", "agent"),
        ("command", "command"),
        ("hook", "hook"),
        ("mcp", "mcp-server"),
        ("MCP", "mcp-server"),
        ("server", "mcp-server"),
        ("connector", "mcp-server"),
        ("mcp-server", "mcp-server"),
        ("style", "output-style"),
        ("output-style", "output-style"),
        ("settings", "settings"),
        ("note", "memory"),
        ("memory", "memory"),
        ("claude", "claude-md"),
        ("CLAUDE-MD", "claude-md"),
    ] {
        assert_eq!(
            parse_args(&["item", word, "docs-search"]),
            ask(item(id, "docs-search", false), false),
            "{word}"
        );
    }
}

#[test]
fn item_joins_a_multi_word_name_and_never_starts_the_app() {
    assert_eq!(
        parse_args(&["item", "skill", "code", "review"]),
        ask(item("skill", "code review", false), false)
    );
}

#[test]
fn item_edit_asks_for_the_editor() {
    for args in [
        &["item", "skill", "code-review", "--edit"][..],
        &["item", "skill", "--edit", "code-review"],
        &["item", "--edit", "skill", "code-review"],
    ] {
        assert_eq!(
            parse_args(args),
            ask(item("skill", "code-review", true), false),
            "{args:?}"
        );
    }
}

#[test]
fn item_with_an_unknown_type_is_a_usage_error_listing_the_types() {
    let message = exit_message(parse_args(&["item", "widget", "x"]));

    assert!(message.contains("unknown type; use one of "), "{message}");
    assert!(message.contains("mcp-server"), "{message}");
}

#[test]
fn item_without_a_name_or_a_type_is_a_usage_error() {
    for args in [&["item", "skill"][..], &["item"]] {
        assert_eq!(exit_code(parse_args(args)), 2, "{args:?}");
    }
}

#[test]
fn file_asks_for_the_absolute_path_without_needing_it_to_exist() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = std::env::current_dir().unwrap();

    assert_eq!(
        parse_args(&["file", "./CLAUDE.md"]),
        ask(
            IpcMessage::File {
                path: cwd.join("CLAUDE.md")
            },
            false
        )
    );
    assert_eq!(
        parse_args(&["file", path_arg(&dir.path().join("a/../CLAUDE.md"))]),
        ask(
            IpcMessage::File {
                path: dir.path().join("CLAUDE.md")
            },
            false
        )
    );
}

#[test]
fn file_without_a_path_is_a_usage_error() {
    assert_eq!(exit_code(parse_args(&["file"])), 2);
}

#[test]
fn session_environment_and_launch_ask_the_running_app_only() {
    for (word, message) in [
        ("session", IpcMessage::Session),
        ("environment", IpcMessage::Environment),
        ("launch", IpcMessage::Launch),
    ] {
        assert_eq!(parse_args(&[word]), ask(message.clone(), false), "{word}");
        assert_eq!(
            parse_args(&[word, "--json"]),
            ask(message, true),
            "{word} --json"
        );
    }
}

fn run_command(id: &str) -> IpcMessage {
    IpcMessage::RunCommand { id: id.into() }
}

fn command_entry(
    id: &str,
    key: Option<&str>,
    title: &str,
    enabled: Option<bool>,
) -> crate::menu::catalog::CommandEntry {
    crate::menu::catalog::CommandEntry {
        id: id.into(),
        title: title.into(),
        menu: None,
        key: key.map(str::to_string),
        enabled,
    }
}

#[test]
fn commands_asks_the_running_app_only() {
    assert_eq!(parse_args(&["commands"]), ask(IpcMessage::Commands, false));
    assert_eq!(
        parse_args(&["commands", "--json"]),
        ask(IpcMessage::Commands, true)
    );
}

#[test]
fn command_runs_the_id_and_asks_the_running_app_only() {
    assert_eq!(
        parse_args(&["command", "page:view.files"]),
        ask(run_command("page:view.files"), false)
    );
    assert_eq!(
        parse_args(&["--json", "command", "project:close"]),
        ask(run_command("project:close"), true)
    );
}

#[test]
fn a_family_prefix_and_its_argument_join_into_one_id() {
    for args in [
        &["command", "app:settings:", "shortcuts"][..],
        &["command", "app:settings:shortcuts"],
    ] {
        assert_eq!(
            parse_args(args),
            ask(run_command("app:settings:shortcuts"), false),
            "{args:?}"
        );
    }
    assert_eq!(
        parse_args(&["command", "project:select:", "/w/projects/northwind-shop"]),
        ask(
            run_command("project:select:/w/projects/northwind-shop"),
            false
        )
    );
}

#[test]
fn command_without_an_id_or_with_a_third_word_is_a_usage_error() {
    for args in [&["command"][..], &["command", "app:settings:", "a", "b"]] {
        assert_eq!(exit_code(parse_args(args)), 2, "{args:?}");
    }
}

#[test]
fn the_help_lists_the_commands_and_command_subcommands_with_an_example() {
    match parse_args(&["--help"]) {
        CliOutcome::Exit { message, code } => {
            assert_eq!(code, 0);
            for word in [
                "commands",
                "command ",
                "claude-manager command app:settings: shortcuts",
            ] {
                assert!(message.contains(word), "{word}");
            }
        }
        other => panic!("expected an exit, got {other:?}"),
    }
}

#[test]
fn the_commands_reply_prints_one_tab_separated_line_per_command() {
    let entries = vec![
        command_entry(
            "app:settings:shortcuts",
            Some("⇧⌘K"),
            "Keyboard Shortcuts…",
            Some(true),
        ),
        command_entry("page:view.files", Some("⌘3"), "Files", None),
        command_entry("app:logs", None, "Open Log Folder", Some(true)),
        command_entry("project:close", None, "Close Project", Some(false)),
        command_entry(
            "claude:launch",
            Some("⇧⌘L"),
            "Launch Claude Code",
            Some(false),
        ),
    ];

    assert_eq!(
        reply::render(
            &IpcMessage::Commands,
            &serde_json::to_value(&entries).unwrap()
        ),
        Ok(Some(
            "app:settings:shortcuts\t⇧⌘K\tKeyboard Shortcuts…\n\
             page:view.files\t⌘3\tFiles\n\
             app:logs\t\tOpen Log Folder\n\
             project:close\t\tClose Project (unavailable)\n\
             claude:launch\t⇧⌘L\tLaunch Claude Code (unavailable)"
                .to_string()
        ))
    );
}

#[test]
fn an_empty_commands_reply_prints_nothing_and_a_malformed_one_is_an_error() {
    assert_eq!(reply::commands_text(&[]), "");
    assert!(unexpected(reply::render(
        &IpcMessage::Commands,
        &serde_json::json!({ "bogus": 1 })
    )));
}

#[test]
fn running_a_command_renders_nothing() {
    assert_eq!(
        reply::render(&run_command("page:view.files"), &serde_json::Value::Null),
        Ok(None)
    );
}

#[test]
fn the_launcher_contracts_replies_have_exactly_their_fields() {
    assert_eq!(
        serde_json::to_value(report::OpenReport {
            profile: PathBuf::from("/w/home/.claude"),
            project: Some(PathBuf::from("/w/projects/shop")),
        })
        .unwrap(),
        serde_json::json!({ "profile": "/w/home/.claude", "project": "/w/projects/shop" })
    );
    assert_eq!(
        serde_json::to_value(report::OpenReport {
            profile: PathBuf::from("/w/home/.claude"),
            project: None,
        })
        .unwrap(),
        serde_json::json!({ "profile": "/w/home/.claude", "project": null })
    );
    assert_eq!(
        serde_json::to_value(reply::StatusReport {
            version: "1.2.3".into(),
            window_visible: true,
        })
        .unwrap(),
        serde_json::json!({ "version": "1.2.3", "windowVisible": true })
    );
}

#[test]
fn open_and_the_window_commands_render_nothing() {
    for message in [
        open(None, None),
        open(
            Some(PathBuf::from("/w/shop")),
            Some(PathBuf::from("/w/home/.claude")),
        ),
    ] {
        assert_eq!(
            reply::render(
                &message,
                &serde_json::json!({ "profile": "/w/home/.claude", "project": null })
            ),
            Ok(None),
            "{message:?}"
        );
    }
}

fn unexpected(result: Result<Option<String>, String>) -> bool {
    result
        .unwrap_err()
        .starts_with("The running Claude Manager sent an unexpected reply: ")
}

fn empty_item_report(title: &str) -> report::ItemReport {
    report::ItemReport {
        id: "user/skill/release-notes".into(),
        title: title.into(),
        kind: "Skill".into(),
        source: None,
        slug: None,
        description: None,
        notice: None,
        state: None,
        path: None,
        display_path: None,
        every_session: None,
        when_used: None,
        read_only: false,
        edit_blocked: None,
        properties: Vec::new(),
    }
}

#[test]
fn a_list_reply_renders_as_the_lists_text() {
    let list = report::ListReport {
        mode: SidebarMode::Types,
        group: Some("skill".into()),
        search: None,
        sections: Vec::new(),
        empty: Some("No items here.".into()),
    };
    let message = IpcMessage::List {
        mode: SidebarMode::Types,
        filter: Some("skill".into()),
    };

    assert_eq!(
        reply::render(&message, &serde_json::to_value(&list).unwrap()),
        Ok(Some("No items here.".to_string()))
    );
}

#[test]
fn item_and_file_replies_render_as_the_items_text() {
    let value = serde_json::to_value(empty_item_report("Release notes")).unwrap();

    for message in [
        item("skill", "release-notes", false),
        IpcMessage::File {
            path: PathBuf::from("/w/a.md"),
        },
    ] {
        assert_eq!(
            reply::render(&message, &value),
            Ok(Some("Release notes\nSkill".to_string())),
            "{message:?}"
        );
    }
}

#[test]
fn a_session_reply_renders_as_the_sessions_text() {
    let session = report::SessionReport {
        tokens: 0,
        total: "≈ 0".into(),
        windows: Vec::new(),
        warning: false,
        blocks: Vec::new(),
    };

    assert_eq!(
        reply::render(
            &IpcMessage::Session,
            &serde_json::to_value(&session).unwrap()
        ),
        Ok(Some("A new session starts with ≈ 0".to_string()))
    );
}

#[test]
fn an_environment_reply_renders_as_the_environments_text() {
    let environment = report::EnvironmentReport {
        profile: "Default".into(),
        profile_path: PathBuf::from("/w/home/.claude"),
        project: None,
        project_path: None,
        every_session: "≈ 1k".into(),
        when_used: "+2k".into(),
        windows: Vec::new(),
        model: "opus".into(),
        warning: false,
        insights: Vec::new(),
        breakdown: Vec::new(),
    };

    assert_eq!(
        reply::render(
            &IpcMessage::Environment,
            &serde_json::to_value(&environment).unwrap()
        ),
        Ok(Some(
            "Default profile, no project\n≈ 1k every session, +2k when used\nModel: opus"
                .to_string()
        ))
    );
}

#[test]
fn a_launch_reply_renders_its_message() {
    let launch = report::LaunchReport {
        message: "Opened Claude Code in Terminal".into(),
    };

    assert_eq!(
        reply::render(&IpcMessage::Launch, &serde_json::to_value(&launch).unwrap()),
        Ok(Some("Opened Claude Code in Terminal".to_string()))
    );
}

#[test]
fn malformed_replies_to_the_reading_subcommands_are_errors() {
    for message in [
        IpcMessage::List {
            mode: SidebarMode::Sources,
            filter: None,
        },
        item("skill", "x", false),
        IpcMessage::File {
            path: PathBuf::from("/w/a.md"),
        },
        IpcMessage::Session,
        IpcMessage::Environment,
        IpcMessage::Launch,
    ] {
        assert!(
            unexpected(reply::render(&message, &serde_json::json!({ "bogus": 1 }))),
            "{message:?}"
        );
    }
}
