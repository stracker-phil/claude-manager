//! The app's own commands; features add theirs with their own `register`.

use tauri::AppHandle;

use super::{Command, CommandBus};
use crate::{environment, folders, preview, terminal, window};

type Bus = CommandBus<AppHandle>;

pub fn register(bus: &mut Bus) {
    bus.add(
        Command::new("app:settings", "Settings…")
            .help("Open Settings")
            .run_now(|app: &AppHandle| window::settings::open(app, None)),
    );
    bus.add_family(
        Command::new("app:settings:", "Settings Page")
            .help("Open Settings at a page or row")
            .hidden()
            .family("<page>")
            .run(|app, page| async move {
                window::settings::open(&app, Some(&page));
                Ok(())
            }),
    );
    bus.add_family(
        Command::new("page:", "Window Action")
            .help("Run one of the main window's own commands (the menus' items for what the page does)")
            .hidden()
            .family("<command>")
            .run(|app, id| async move {
                window::run_page_command(&app, &id);
                Ok(())
            }),
    );
    bus.add(
        Command::new("window:close", "Close Window")
            .help("Hide the window in front")
            .hidden()
            .run_now(window::close_focused),
    );
    bus.add(
        Command::new("app:logs", "Open Log Folder")
            .run(|app| async move { folders::open_log_folder(&app) }),
    );
    bus.add(
        Command::new("app:data", "Show Data Folder")
            .help("Show the folder with Claude Manager's settings in Finder")
            .run(|app| async move { folders::open_data_folder(&app) }),
    );
    bus.add(Command::new("app:quit", "Quit Claude Manager").run_now(|app: &AppHandle| app.exit(0)));
    environment::commands::register(bus);
    preview::commands::register(bus);
    terminal::commands::register(bus);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registered() -> Bus {
        let mut bus = Bus::default();
        register(&mut bus);
        bus
    }

    #[test]
    fn the_app_commands_have_their_titles_and_visibility() {
        let bus = registered();

        for (id, title, hidden) in [
            ("app:settings", "Settings…", false),
            ("app:quit", "Quit Claude Manager", false),
            ("app:logs", "Open Log Folder", false),
            ("app:data", "Show Data Folder", false),
            ("window:close", "Close Window", true),
            ("project:open", "Open Project…", false),
            ("environment:reload", "Reload", false),
        ] {
            let info = bus
                .info(id)
                .unwrap_or_else(|| panic!("{id} is not registered"));
            assert_eq!(info.title, title, "{id}");
            assert_eq!(info.hidden, hidden, "{id}");
        }
    }

    #[test]
    fn the_environment_commands_explain_what_they_do() {
        let bus = registered();

        for (id, help) in [
            ("project:open", "Choose a project folder to open"),
            ("environment:reload", "Scan Claude Code's files again"),
        ] {
            assert_eq!(bus.info(id).unwrap().help, help, "{id}");
        }
    }

    #[test]
    fn launch_claude_code_is_registered_with_its_title_and_help() {
        let bus = registered();
        let info = bus.info("claude:launch").unwrap();

        assert_eq!(info.title, "Launch Claude Code");
        assert_eq!(
            info.help,
            "Open a terminal with Claude Code in the project, on the open profile"
        );
        assert!(!info.hidden);
    }

    #[test]
    fn show_data_folder_explains_what_it_opens() {
        assert_eq!(
            registered().info("app:data").unwrap().help,
            "Show the folder with Claude Manager's settings in Finder"
        );
    }

    #[test]
    fn settings_opens_from_its_own_command() {
        let bus = registered();
        let info = bus.info("app:settings").unwrap();
        assert_eq!(info.help, "Open Settings");
    }

    #[test]
    fn settings_page_ids_resolve_to_the_hidden_settings_page_family() {
        let bus = registered();

        let id = "app:settings:status";
        assert!(bus.knows(id));
        let info = bus.info(id).unwrap();
        assert_eq!(info.title, "Settings Page");
        assert_eq!(info.help, "Open Settings at a page or row");
        assert!(info.hidden);
        assert_eq!(bus.family("app:settings:").unwrap().arg, "<page>");
    }

    #[test]
    fn page_command_ids_resolve_to_the_hidden_window_action_family() {
        let bus = registered();

        for id in [
            "page:view.toggleSidebar",
            "page:palette.open",
            "page:view.sources",
            "page:list.everySessionOnly",
            "page:list.search",
            "page:go.type.skill",
        ] {
            assert!(bus.knows(id), "{id}");
            let info = bus.info(id).unwrap();
            assert_eq!(info.title, "Window Action", "{id}");
            assert!(info.hidden, "{id}");
        }
        assert_eq!(bus.family("page:").unwrap().arg, "<command>");
    }

    #[test]
    fn preview_include_ids_resolve_to_the_hidden_source_family() {
        let bus = registered();

        let info = bus.info("preview:include:x").unwrap();

        assert!(bus.knows("preview:include:plugin:review-kit@example-tools"));
        assert_eq!(info.title, "Include Source");
        assert!(info.hidden);
        assert_eq!(bus.family("preview:include:").unwrap().arg, "<source>");
    }

    #[test]
    fn reset_preview_is_a_visible_command_with_its_title() {
        let bus = registered();

        let info = bus.info("preview:reset").unwrap();

        assert_eq!(info.title, "Reset Preview");
        assert!(!info.hidden);
    }

    #[test]
    fn close_project_is_a_visible_command_with_its_title() {
        let bus = registered();

        let info = bus.info("project:close").unwrap();

        assert_eq!(info.title, "Close Project");
        assert!(!info.hidden);
    }

    #[test]
    fn the_switching_ids_resolve_to_hidden_commands() {
        let bus = registered();

        for (id, title) in [
            (
                "project:select:/w/projects/northwind-shop",
                "Open Recent Project",
            ),
            ("profile:select:/w/home/.claude-work", "Switch Profile"),
            ("environment:continueSwitch", "Continue Switching"),
        ] {
            let info = bus.info(id).unwrap_or_else(|| panic!("{id} is unknown"));
            assert_eq!(info.title, title, "{id}");
            assert!(info.hidden, "{id}");
        }
        assert_eq!(bus.family("project:select:").unwrap().arg, "<folder>");
        assert_eq!(bus.family("profile:select:").unwrap().arg, "<folder>");
    }

    #[test]
    fn the_visible_commands_leave_out_the_families_and_hidden_commands() {
        let visible: Vec<String> = registered()
            .visible()
            .into_iter()
            .map(|(id, _)| id)
            .collect();

        for id in [
            "project:close",
            "app:settings",
            "preview:reset",
            "project:open",
        ] {
            assert!(visible.iter().any(|v| v == id), "{id}");
        }
        for id in [
            "project:select:<folder>",
            "profile:select:<folder>",
            "environment:continueSwitch",
            "page:<command>",
            "window:close",
        ] {
            assert!(!visible.iter().any(|v| v == id), "{id}");
        }
    }

    #[test]
    fn ids_outside_the_registered_ones_are_unknown() {
        let bus = registered();
        for id in ["app:nope", "settings", "window:open"] {
            assert!(!bus.knows(id), "{id}");
        }
    }
}
