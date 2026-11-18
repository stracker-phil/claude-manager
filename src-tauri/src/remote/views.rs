//! The reading subcommands: the list of a mode, the session preview and the overview of the open environment, as
//! the reports `cli::text` prints.

use tauri::AppHandle;

use crate::cli::report::{EnvironmentReport, ListReport, SessionReport};
use crate::environment::commands::{with_resolve_context, with_scan};
use crate::error::AppResult;
use crate::list::{ListQuery, view_for};
use crate::navigation::list_query;
use crate::overview::commands::now_ms;
use crate::store::ui::SidebarMode;
use crate::{overview, preview};

/// `sources`, `types`, `files`: everything in `mode`, or the group or search `filter` stands for.
pub async fn list(
    app: AppHandle,
    mode: SidebarMode,
    filter: Option<String>,
) -> AppResult<ListReport> {
    with_scan(app, move |paths, environment, scan, selection| {
        let everything = ListQuery {
            mode,
            ..ListQuery::default()
        };
        let all = view_for(paths, selection, &environment, scan, &everything);
        let query = list_query(mode, filter.as_deref(), &all.sidebar);
        if query == everything {
            return ListReport::new(&query, &all);
        }
        ListReport::new(
            &query,
            &view_for(paths, selection, &environment, scan, &query),
        )
    })
    .await
}

/// `session`: the preview with every source on.
pub async fn session(app: AppHandle) -> AppResult<SessionReport> {
    with_resolve_context(app, |paths, scan, context, _| {
        SessionReport::new(&preview::build(
            scan,
            context,
            &preview::PreviewSwitches::default(),
            paths.home(),
        ))
    })
    .await
}

/// `environment`: the overview of the open environment.
pub async fn environment(app: AppHandle) -> AppResult<EnvironmentReport> {
    with_scan(app, |paths, environment, scan, _| {
        let overview = overview::build(&environment, scan, paths.home(), now_ms());
        EnvironmentReport::new(&environment, &overview)
    })
    .await
}
