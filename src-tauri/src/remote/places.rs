//! The subcommands that move the window: `open` switches the environment, `item` and `file` select a row (and
//! `--edit` opens the editor), each answering with what it now shows.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::cli::report::{ItemReport, OpenReport};
use crate::detail::for_row;
use crate::edits::commands::with_editor;
use crate::edits::editor;
use crate::environment::commands::select_environment;
use crate::error::{AppError, AppResult};
use crate::launch::{self, LaunchEvent};
use crate::list::{ListQuery, view_for};
use crate::navigation::{RowTarget, file_target, item_named};
use crate::state::AppState;
use crate::store::ui::SidebarMode;
use crate::window;

/// `open`: the folder `project` in the profile folder `profile`, each `None` keeping the open one; refused while
/// the window has unsaved changes.
pub async fn open(
    app: &AppHandle,
    project: Option<PathBuf>,
    profile: Option<PathBuf>,
) -> AppResult<OpenReport> {
    let state = app.state::<AppState>();
    let open = state.environment.selection();
    let profile = profile.unwrap_or_else(|| open.profile.clone());
    let project = project.or_else(|| open.project.clone());
    let switching = profile != open.profile || project != open.project;
    if switching && state.editing.unsaved() {
        window::show_main(app);
        return Err(AppError::Conflict(
            "The window has unsaved changes; save or discard them first".into(),
        ));
    }
    select_environment(app.clone(), profile, project).await?;
    window::show_main(app);
    let now = state.environment.selection();
    Ok(OpenReport {
        profile: now.profile,
        project: now.project,
    })
}

/// `item`: selects the item of the type `type_id` named `name`; `edit` opens the editor, refused for an item
/// that can't be edited.
pub async fn item(
    app: AppHandle,
    type_id: String,
    name: String,
    edit: bool,
) -> AppResult<ItemReport> {
    let (report, target) = with_editor(app.clone(), move |context| {
        let item = item_named(context.detail.environment, &type_id, &name)?;
        let mut detail = for_row(context.detail, &item.id)?;
        detail.edit_blocked = editor::blocked(context, &item.id);
        if edit && let Some(reason) = &detail.edit_blocked {
            return Err(AppError::Invalid(format!(
                "Can't edit {}: {reason}",
                detail.title
            )));
        }
        Ok((ItemReport::new(&detail), RowTarget::item(item)))
    })
    .await?;
    launch::queue_event(
        &app,
        LaunchEvent::Select {
            target,
            mode: None,
            edit,
        },
    );
    Ok(report)
}

/// `file`: selects the file at `path` in Files mode, or a file only an import names in Sources mode.
pub async fn file(app: AppHandle, path: PathBuf) -> AppResult<ItemReport> {
    let (report, target, mode) = with_editor(app.clone(), move |context| {
        let detail = context.detail;
        let view = |mode| {
            let query = ListQuery {
                mode,
                ..ListQuery::default()
            };
            view_for(
                detail.paths,
                detail.selection,
                detail.environment,
                detail.scan,
                &query,
            )
        };
        let (target, mode) = file_target(
            &view(SidebarMode::Files),
            || view(SidebarMode::Sources),
            &path,
        )?;
        let mut row_detail = for_row(detail, &target.id)?;
        row_detail.edit_blocked = editor::blocked(context, &target.id);
        Ok((ItemReport::new(&row_detail), target, mode))
    })
    .await?;
    launch::queue_event(
        &app,
        LaunchEvent::Select {
            target,
            mode: Some(mode),
            edit: false,
        },
    );
    Ok(report)
}
