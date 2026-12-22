//! The menu items' keys for Settings → Shortcuts, and the check a new key passes before it is stored; both read
//! the planned menu bar (`Plan::shortcuts`, `Plan::check_key`).

use burrow_core::keybindings::{KeyDefaults, KeyEdit};
use burrow_core::keys::KeyOverrides;
use burrow_tauri::menu::{KeyRefusal, MenuShortcut, Plan};
use tauri::AppHandle;

use super::plan_now;
use crate::error::{AppError, AppResult};

/// Every item that takes a key, enabled or not, in menu order; the page types them with `@burrow/ui`'s
/// `MenuShortcut`.
pub fn listed(plan: &Plan) -> Vec<MenuShortcut> {
    plan.shortcuts()
}

/// Refuses an edit that gives a menu item a key it can't carry: it must have ⌘ or ⌃ (or be a function key). Any
/// other command (a page command) takes every readable key.
pub fn check(plan: &Plan, edit: &KeyEdit) -> AppResult<()> {
    let mut given = KeyOverrides::default();
    edit.apply_to(&mut given, &KeyDefaults::default())?;
    for (command, key) in &given {
        if let Some(key) = key
            && plan.item(command).is_some()
        {
            plan.check_key(command, key).map_err(refused)?;
        }
    }
    Ok(())
}

/// The planned menu bar a recorded key is checked against.
pub fn current_plan(app: &AppHandle) -> Plan {
    plan_now(app)
}

fn refused(refusal: KeyRefusal) -> AppError {
    let message = match refusal {
        KeyRefusal::TakesNoKey | KeyRefusal::Reserved(_) => refusal.to_string(),
        KeyRefusal::Unreadable | KeyRefusal::NotOnMenu(_) => {
            "A menu shortcut needs ⌘ or ⌃ and a letter, digit or named key".to_string()
        }
    };
    AppError::InvalidField {
        field: "shortcut".into(),
        message,
    }
}

#[tauri::command]
pub fn menu_shortcuts(app: AppHandle) -> Vec<MenuShortcut> {
    listed(&current_plan(&app))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::bar::menus;
    use crate::store::settings::Shortcuts;
    use burrow_core::bus::CommandStatus;
    use burrow_tauri::menu::plan;

    struct KnownButDisabled(&'static [&'static str]);

    impl CommandStatus for KnownButDisabled {
        fn knows(&self, id: &str) -> bool {
            self.0.contains(&id)
        }

        fn is_enabled(&self, _id: &str) -> bool {
            false
        }

        fn is_checked(&self, _id: &str) -> bool {
            false
        }
    }

    fn planned(status: &KnownButDisabled, shortcuts: &Shortcuts) -> Plan {
        plan(&menus(&[], &[]), status, shortcuts)
    }

    fn listed_with(status: &KnownButDisabled, shortcuts: &Shortcuts) -> Vec<MenuShortcut> {
        listed(&planned(status, shortcuts))
    }

    fn check_on_menu_bar(edit: &KeyEdit) -> AppResult<()> {
        check(&planned(&KnownButDisabled(ALL), &Shortcuts::new()), edit)
    }

    fn shortcut_error(message: &str) -> AppResult<()> {
        Err(AppError::InvalidField {
            field: "shortcut".to_string(),
            message: message.to_string(),
        })
    }

    const ALL: &[&str] = &[
        "app:settings",
        "app:quit",
        "project:open",
        "window:close",
        "page:list.search",
        "page:view.toggleSidebar",
        "page:view.environment",
        "page:view.sessionPreview",
        "page:view.sources",
        "page:view.types",
        "page:view.files",
        "page:list.everySessionOnly",
        "page:list.sortByCost",
        "preview:reset",
        "environment:reload",
        "page:palette.open",
        "page:palette.projects",
        "page:palette.goTo",
        "claude:launch",
        "page:history.back",
        "page:history.forward",
        "page:go.type.claude-md",
        "page:go.type.rule",
        "page:go.type.skill",
        "page:go.type.agent",
        "page:go.type.command",
        "page:go.type.hook",
        "page:go.type.mcp-server",
        "page:go.type.output-style",
        "page:go.type.settings",
        "page:go.type.memory",
        "page:item.edit",
        "page:item.save",
        "page:item.showChanges",
        "page:item.history",
        "page:item.new",
        "page:file.new",
        "page:item.duplicate",
        "page:item.move",
        "page:item.rename",
        "page:item.convertToSkill",
        "page:item.outline",
        "page:item.showSource",
        "page:item.showWinner",
        "page:item.nextIssue",
        "page:item.revealInFinder",
        "page:item.copyPath",
        "app:settings:shortcuts",
        "app:logs",
        "app:data",
    ];

    fn overrides(command: &str, key: Option<&str>) -> Shortcuts {
        let mut shortcuts = Shortcuts::new();
        shortcuts.insert(command.to_string(), key.map(str::to_string));
        shortcuts
    }

    fn find<'a>(listed: &'a [MenuShortcut], command: &str) -> &'a MenuShortcut {
        listed
            .iter()
            .find(|item| item.command == command)
            .unwrap_or_else(|| panic!("{command} is not listed"))
    }

    fn keys(item: &MenuShortcut) -> (Option<&str>, Option<&str>) {
        (item.default_key.as_deref(), item.key.as_deref())
    }

    #[test]
    fn every_known_item_is_listed_in_menu_order_even_when_disabled() {
        let listed = listed_with(&KnownButDisabled(ALL), &Shortcuts::new());
        let commands: Vec<&str> = listed.iter().map(|item| item.command.as_str()).collect();
        assert_eq!(
            commands,
            [
                "app:settings",
                "app:quit",
                "page:item.new",
                "page:file.new",
                "project:open",
                "page:palette.projects",
                "claude:launch",
                "window:close",
                "page:view.toggleSidebar",
                "environment:reload",
                "page:palette.open",
                "page:history.back",
                "page:history.forward",
                "page:palette.goTo",
                "page:view.environment",
                "page:view.sessionPreview",
                "page:view.sources",
                "page:view.types",
                "page:view.files",
                "page:go.type.claude-md",
                "page:go.type.memory",
                "page:go.type.rule",
                "page:go.type.skill",
                "page:go.type.agent",
                "page:go.type.command",
                "page:go.type.hook",
                "page:go.type.mcp-server",
                "page:go.type.output-style",
                "page:go.type.settings",
                "page:list.search",
                "page:list.everySessionOnly",
                "page:list.sortByCost",
                "preview:reset",
                "page:item.edit",
                "page:item.save",
                "page:item.showChanges",
                "page:item.history",
                "page:item.duplicate",
                "page:item.move",
                "page:item.rename",
                "page:item.convertToSkill",
                "page:item.outline",
                "page:item.showSource",
                "page:item.showWinner",
                "page:item.nextIssue",
                "page:item.revealInFinder",
                "page:item.copyPath",
                "app:settings:shortcuts",
                "app:logs",
                "app:data",
            ]
        );
    }

    #[test]
    fn items_of_unknown_commands_are_left_out() {
        let listed = listed_with(
            &KnownButDisabled(&["app:logs", "test:unrelated"]),
            &Shortcuts::new(),
        );
        let commands: Vec<&str> = listed.iter().map(|item| item.command.as_str()).collect();
        assert_eq!(commands, ["app:logs"]);
    }

    #[test]
    fn an_item_lists_its_menu_label_and_command() {
        let listed = listed_with(&KnownButDisabled(ALL), &Shortcuts::new());
        assert_eq!(
            listed[0],
            MenuShortcut {
                menu: crate::APP_NAME.to_string(),
                label: "Settings…".to_string(),
                command: "app:settings".to_string(),
                default_key: Some("Mod+,".to_string()),
                key: Some("Mod+,".to_string()),
            }
        );
        let palette = find(&listed, "page:palette.open");
        assert_eq!(palette.menu, "View");
        assert_eq!(palette.label, "Command Palette…");
    }

    #[test]
    fn default_and_current_keys_are_in_the_pages_notation() {
        let listed = listed_with(&KnownButDisabled(ALL), &Shortcuts::new());
        for (command, key) in [
            ("app:settings", Some("Mod+,")),
            ("app:quit", Some("Mod+Q")),
            ("project:open", Some("Mod+O")),
            ("page:palette.projects", Some("Mod+Ctrl+P")),
            ("claude:launch", Some("Mod+Shift+L")),
            ("page:history.back", Some("Mod+[")),
            ("page:history.forward", Some("Mod+]")),
            ("page:palette.goTo", Some("Mod+P")),
            ("window:close", Some("Mod+W")),
            ("page:view.toggleSidebar", Some("Mod+Ctrl+S")),
            ("environment:reload", Some("Mod+R")),
            ("page:palette.open", Some("Mod+K")),
            ("page:list.search", Some("Mod+F")),
            ("page:view.environment", None),
            ("page:view.sessionPreview", Some("Mod+0")),
            ("page:view.sources", Some("Mod+1")),
            ("page:view.types", Some("Mod+2")),
            ("page:view.files", Some("Mod+3")),
            ("page:list.everySessionOnly", Some("Mod+Alt+A")),
            ("page:list.sortByCost", None),
            ("preview:reset", None),
            ("page:go.type.claude-md", Some("Mod+Alt+1")),
            ("page:go.type.memory", Some("Mod+Alt+2")),
            ("page:go.type.rule", Some("Mod+Alt+3")),
            ("page:go.type.skill", Some("Mod+Alt+4")),
            ("page:go.type.agent", Some("Mod+Alt+5")),
            ("page:go.type.command", Some("Mod+Alt+6")),
            ("page:go.type.hook", Some("Mod+Alt+7")),
            ("page:go.type.mcp-server", Some("Mod+Alt+8")),
            ("page:go.type.output-style", Some("Mod+Alt+9")),
            ("page:go.type.settings", None),
            ("page:item.edit", Some("Mod+E")),
            ("page:item.save", Some("Mod+S")),
            ("page:item.showChanges", Some("Mod+Shift+D")),
            ("page:item.history", None),
            ("page:item.new", Some("Mod+N")),
            ("page:file.new", Some("Mod+Alt+N")),
            ("page:item.duplicate", Some("Mod+D")),
            ("page:item.move", None),
            ("page:item.rename", None),
            ("page:item.convertToSkill", None),
            ("page:item.outline", None),
            ("page:item.showSource", Some("Mod+Alt+U")),
            ("page:item.showWinner", Some("Mod+J")),
            ("page:item.nextIssue", Some("Mod+'")),
            ("page:item.revealInFinder", Some("Mod+Alt+R")),
            ("page:item.copyPath", Some("Mod+Alt+C")),
            ("app:settings:shortcuts", Some("Mod+Shift+K")),
            ("app:logs", None),
            ("app:data", None),
        ] {
            assert_eq!(keys(find(&listed, command)), (key, key), "{command}");
        }
    }

    #[test]
    fn an_override_changes_the_current_key_and_keeps_the_default() {
        let listed = listed_with(
            &KnownButDisabled(ALL),
            &overrides("page:palette.open", Some("cmd+alt+p")),
        );
        assert_eq!(
            keys(find(&listed, "page:palette.open")),
            (Some("Mod+K"), Some("Mod+Alt+P"))
        );
        assert_eq!(
            keys(find(&listed, "app:settings")),
            (Some("Mod+,"), Some("Mod+,"))
        );
    }

    #[test]
    fn quit_can_be_rebound() {
        let listed = listed_with(
            &KnownButDisabled(ALL),
            &overrides("app:quit", Some("Mod+Shift+Q")),
        );
        assert_eq!(
            keys(find(&listed, "app:quit")),
            (Some("Mod+Q"), Some("Mod+Shift+Q"))
        );
    }

    #[test]
    fn a_null_override_leaves_no_current_key_and_keeps_the_default() {
        let listed = listed_with(&KnownButDisabled(ALL), &overrides("app:settings", None));
        assert_eq!(keys(find(&listed, "app:settings")), (Some("Mod+,"), None));
    }

    #[test]
    fn an_override_menus_cannot_take_still_wins_as_the_current_key() {
        let listed = listed_with(
            &KnownButDisabled(ALL),
            &overrides("app:settings", Some("Q")),
        );
        assert_eq!(
            keys(find(&listed, "app:settings")),
            (Some("Mod+,"), Some("Q"))
        );
    }

    #[test]
    fn an_override_gives_a_key_to_an_item_without_a_default() {
        let listed = listed_with(
            &KnownButDisabled(ALL),
            &overrides("app:logs", Some("Ctrl+L")),
        );
        assert_eq!(keys(find(&listed, "app:logs")), (None, Some("Ctrl+L")));
    }

    #[test]
    fn a_menu_key_without_command_or_control_is_refused_as_a_shortcut_field() {
        for command in ["app:settings", "app:quit", "page:palette.open"] {
            for key in ["K", "Shift+K", "Alt+K", "Mod+Nope"] {
                assert_eq!(
                    check_on_menu_bar(&KeyEdit::set(command, key)),
                    shortcut_error("A menu shortcut needs ⌘ or ⌃ and a letter, digit or named key"),
                    "{command} {key:?}"
                );
            }
        }
    }

    #[test]
    fn text_without_exactly_one_key_is_refused_for_menu_and_page_commands() {
        for command in ["app:settings", "overview.open"] {
            for key in ["", "Mod+K+L", "Mod+Shift"] {
                assert_eq!(
                    check_on_menu_bar(&KeyEdit::set(command, key)),
                    shortcut_error("A shortcut needs one key"),
                    "{command} {key:?}"
                );
            }
        }
    }

    #[test]
    fn a_key_macos_keeps_for_its_own_menu_is_refused_with_the_reason() {
        assert_eq!(
            check_on_menu_bar(&KeyEdit::set("app:settings", "Mod+H")),
            shortcut_error("macOS keeps this key for Hide.")
        );
    }

    #[test]
    fn a_menu_item_takes_a_command_or_control_key_in_any_spelling() {
        for (command, key) in [
            ("app:settings", "cmd+shift+k"),
            ("app:settings", "CmdOrCtrl+Shift+K"),
            ("app:settings", "Mod+Shift+K"),
            ("app:settings", "shift+ctrl+cmd+alt+x"),
            ("app:settings", "Cmd+Comma"),
            ("app:settings", "Ctrl+Esc"),
            ("app:quit", "cmd+q"),
        ] {
            assert_eq!(
                check_on_menu_bar(&KeyEdit::set(command, key)),
                Ok(()),
                "{command} {key}"
            );
        }
    }

    fn plan_with_list_items() -> Plan {
        use crate::menu::lists::{EntryKind, ListEntry, PROFILE};
        use crate::preview::PreviewLayer;

        let lists = vec![(
            &PROFILE,
            vec![ListEntry {
                command: "profile:select:work".to_string(),
                label: "Work".to_string(),
                kind: EntryKind::Check(true),
                palette_label: None,
            }],
        )];
        let layers = [PreviewLayer {
            key: "user".to_string(),
            label: "User".to_string(),
            icon: crate::list::Icon::User,
            amount: "1k".to_string(),
            on: true,
            turned_off: false,
            switched: false,
            hint: String::new(),
        }];
        plan(
            &menus(&lists, &layers),
            &KnownButDisabled(&[
                "app:settings",
                "profile:select:work",
                "preview:include:user",
            ]),
            &Shortcuts::new(),
        )
    }

    #[test]
    fn a_list_entry_or_preview_include_is_refused_a_shortcut_as_taking_no_key() {
        let plan = plan_with_list_items();

        for command in ["profile:select:work", "preview:include:user"] {
            assert_eq!(
                check(&plan, &KeyEdit::set(command, "Mod+Shift+K")),
                shortcut_error("This menu item takes no shortcut."),
                "{command}"
            );
        }
    }

    #[test]
    fn list_entries_are_not_offered_for_a_shortcut() {
        let listed = listed(&plan_with_list_items());

        let commands: Vec<&str> = listed.iter().map(|item| item.command.as_str()).collect();
        assert_eq!(commands, ["app:settings"]);
    }

    #[test]
    fn a_bare_function_key_is_accepted_for_a_menu_item() {
        for key in ["F5", "f12"] {
            assert_eq!(
                check_on_menu_bar(&KeyEdit::set("app:settings", key)),
                Ok(()),
                "{key}"
            );
        }
    }

    #[test]
    fn the_command_is_matched_to_a_menu_item_after_trimming() {
        assert_eq!(
            check_on_menu_bar(&KeyEdit::set(" app:settings ", "K")),
            shortcut_error("A menu shortcut needs ⌘ or ⌃ and a letter, digit or named key")
        );
    }

    #[test]
    fn page_commands_take_every_readable_key() {
        for key in ["K", "cmd+shift+k", "Alt+Down", "Mod+Nope", "Mod+H"] {
            assert_eq!(
                check_on_menu_bar(&KeyEdit::set("overview.open", key)),
                Ok(()),
                "{key:?}"
            );
        }
    }

    #[test]
    fn clearing_and_resetting_always_pass() {
        let plan = plan_with_list_items();

        for command in ["app:settings", "profile:select:work", "overview.open"] {
            for edit in [
                KeyEdit::clear(command),
                KeyEdit::reset(command),
                KeyEdit::reset(command).taking_from(["app:settings"]),
            ] {
                assert_eq!(check(&plan, &edit), Ok(()), "{edit:?}");
            }
        }
        assert_eq!(check(&plan, &KeyEdit::reset_all()), Ok(()));
    }

    #[test]
    fn a_reassigning_edit_is_judged_by_the_key_it_sets_only() {
        let plan = plan_with_list_items();

        assert_eq!(
            check(
                &plan,
                &KeyEdit::set("app:settings", "Mod+Shift+K")
                    .taking_from(["profile:select:work", "preview:include:user"])
            ),
            Ok(())
        );
        assert_eq!(
            check(
                &plan,
                &KeyEdit::set("overview.open", "K").taking_from(["app:settings"])
            ),
            Ok(())
        );
        assert_eq!(
            check(
                &plan,
                &KeyEdit::set("app:settings", "K").taking_from(["overview.open"])
            ),
            shortcut_error("A menu shortcut needs ⌘ or ⌃ and a letter, digit or named key")
        );
    }

    #[test]
    fn a_menu_shortcut_serializes_with_camel_case_fields() {
        let shortcut = MenuShortcut {
            menu: "View".to_string(),
            label: "Toggle Sidebar".to_string(),
            command: "page:view.toggleSidebar".to_string(),
            default_key: Some("Mod+Ctrl+S".to_string()),
            key: None,
        };
        assert_eq!(
            serde_json::to_value(&shortcut).unwrap(),
            serde_json::json!({
                "menu": "View",
                "label": "Toggle Sidebar",
                "command": "page:view.toggleSidebar",
                "defaultKey": "Mod+Ctrl+S",
                "key": null,
            })
        );
    }
}
