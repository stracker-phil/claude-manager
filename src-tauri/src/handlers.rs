//! Every Tauri command the page can invoke.

use tauri::ipc::Invoke;

use crate::detail::commands as detail;
use crate::edits::commands as edits;
use crate::edits::ops::commands as ops;
use crate::environment::commands as environment;
use crate::history::commands as history;
use crate::list::commands as list;
use crate::navigation::commands as navigation;
use crate::overview::commands as overview;
use crate::preview::commands as preview;
use crate::store::settings::commands as settings;
use crate::terminal::commands as terminal;
use crate::{bus, commands, menu, sessions, status};

pub fn handlers() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::open_url,
        commands::launch_listen,
        commands::log_frontend_error,
        bus::app::run_command,
        menu::palette::menu_commands,
        menu::shortcuts::menu_shortcuts,
        menu::hints::status_hints,
        menu::pause_menu_keys,
        status::app_status,
        settings::get_settings,
        settings::set_appearance,
        settings::set_shortcut,
        settings::reassign_shortcut,
        settings::reset_shortcut,
        settings::set_core_tokens,
        settings::set_warn_above,
        settings::set_context_window,
        settings::set_terminal,
        settings::set_record_usage,
        crate::usage::usage_record,
        terminal::list_terminals,
        terminal::launch_unavailable,
        environment::get_environment,
        environment::select_project,
        environment::select_profile,
        environment::select_environment,
        environment::list_profiles,
        environment::recent_projects,
        environment::profile_entries,
        environment::choose_profile_dir,
        environment::remove_profile_dir,
        environment::reload_environment,
        list::list_view,
        list::selection_summary,
        list::get_ui_state,
        list::save_ui_state,
        list::review_layout,
        list::set_review_layout,
        list::pane_layout,
        list::set_pane_widths,
        detail::item_detail,
        detail::reveal_in_finder,
        edits::item_draft,
        edits::check_draft,
        edits::plan_item_edit,
        edits::apply_plan,
        edits::discard_plan,
        edits::set_unsaved_changes,
        ops::new_item_form,
        ops::check_new_item,
        ops::plan_new_item,
        ops::new_file_form,
        ops::check_new_file,
        ops::plan_new_file,
        ops::transfer_form,
        ops::check_transfer,
        ops::plan_transfer,
        ops::plan_removal,
        ops::plan_plugin_removal,
        ops::apply_removal,
        ops::apply_operation,
        ops::landing_row,
        history::file_history,
        history::history_changes,
        history::plan_revert,
        history::history_info,
        history::clear_history,
        overview::get_overview,
        preview::session_preview,
        sessions::commands::session_list_view,
        sessions::commands::session_detail_view,
        sessions::commands::resume_session,
        sessions::commands::session_export_preview,
        sessions::commands::save_session_export,
        preview::preview_switches,
        navigation::go_to_items,
        navigation::note_item_opened,
        navigation::glossary,
    ]
}
