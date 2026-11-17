//! The open environment: the selection, its last scan (one per environment, dropped when files change) and the
//! text of `claude mcp list` (kept across file changes, since it takes seconds; Reload asks again).

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use super::profiles::ProfileInfo;
use super::selection::{ProjectInfo, Selection};
use super::watcher::EnvWatch;
use super::{Environment, ResolveContext, resolve};
use crate::claude_paths::{ClaudePaths, Profile};
use crate::connectors::McpList;
use crate::error::AppResult;
use crate::lock::MutexExt;
use crate::scan::{self, Scan};

/// One scan and what resolving needs from outside it.
struct Snapshot {
    scan: Scan,
    project_state: Option<Map<String, Value>>,
}

struct Current {
    selection: Selection,
    snapshot: Option<Arc<Snapshot>>,
    /// Counts invalidations, so a scan that started before one isn't kept.
    generation: u64,
}

pub struct EnvironmentState {
    current: Mutex<Current>,
    listing: Mutex<Option<(Selection, AppResult<String>)>>,
    watch: Mutex<Option<EnvWatch>>,
}

impl EnvironmentState {
    pub fn new(selection: Selection) -> Self {
        Self {
            current: Mutex::new(Current {
                selection,
                snapshot: None,
                generation: 0,
            }),
            listing: Mutex::default(),
            watch: Mutex::default(),
        }
    }

    pub fn selection(&self) -> Selection {
        self.current.lock_unpoisoned().selection.clone()
    }

    /// Opens `selection`; whether it differs from the open one.
    pub fn select(&self, selection: Selection) -> bool {
        let mut current = self.current.lock_unpoisoned();
        if current.selection == selection {
            return false;
        }
        current.selection = selection;
        current.snapshot = None;
        current.generation += 1;
        true
    }

    /// Files changed: the next read scans again.
    pub fn invalidate(&self) {
        let mut current = self.current.lock_unpoisoned();
        current.snapshot = None;
        current.generation += 1;
    }

    /// Reload: scans again and asks `claude mcp list` again.
    pub fn reload(&self) {
        *self.listing.lock_unpoisoned() = None;
        self.invalidate();
    }

    /// Replaces the watcher; `None` stops watching.
    pub fn set_watch(&self, watch: Option<EnvWatch>) {
        *self.watch.lock_unpoisoned() = watch;
    }

    /// The open environment, resolved; scans (blocking) when the last scan is gone.
    pub fn environment(
        &self,
        paths: &ClaudePaths,
        mcp: &dyn McpList,
        core_tokens: u32,
    ) -> Environment {
        self.with_scan(paths, mcp, core_tokens, |environment, _, _| environment)
    }

    /// Runs `view` on the open environment, the scan it was resolved from and the selection; scans (blocking)
    /// when the last scan is gone.
    pub fn with_scan<R>(
        &self,
        paths: &ClaudePaths,
        mcp: &dyn McpList,
        core_tokens: u32,
        view: impl FnOnce(Environment, &Scan, &Selection) -> R,
    ) -> R {
        self.with_context(paths, mcp, core_tokens, |scan, context, selection| {
            view(resolve(scan, context), scan, selection)
        })
    }

    /// Runs `view` on the open environment's scan, what resolving it needs and the selection, for views that
    /// resolve it differently (the session preview with sources switched off); scans (blocking) when the last
    /// scan is gone.
    pub fn with_context<R>(
        &self,
        paths: &ClaudePaths,
        mcp: &dyn McpList,
        core_tokens: u32,
        view: impl FnOnce(&Scan, &ResolveContext, &Selection) -> R,
    ) -> R {
        let (selection, snapshot, generation) = {
            let current = self.current.lock_unpoisoned();
            (
                current.selection.clone(),
                current.snapshot.clone(),
                current.generation,
            )
        };
        let snapshot = snapshot.unwrap_or_else(|| {
            let fresh = Arc::new(self.scan(paths, mcp, &selection));
            let mut current = self.current.lock_unpoisoned();
            if current.generation == generation {
                current.snapshot = Some(fresh.clone());
            }
            fresh
        });
        let profile = selection.profile(paths);
        let context = ResolveContext {
            profile: ProfileInfo::new(paths, &profile),
            project: selection
                .project
                .as_deref()
                .map(|root| ProjectInfo::new(paths, root)),
            core_tokens,
            project_state: snapshot.project_state.clone(),
        };
        view(&snapshot.scan, &context, &selection)
    }

    fn scan(&self, paths: &ClaudePaths, mcp: &dyn McpList, selection: &Selection) -> Snapshot {
        let target = selection.target(paths);
        let listing = CachedListing {
            inner: mcp,
            selection,
            cache: &self.listing,
        };
        Snapshot {
            scan: scan::scan(&target, &listing),
            project_state: selection
                .project
                .as_deref()
                .and_then(|root| project_state(&target.profile, root)),
        }
    }
}

/// `claude mcp list` once per selection, until Reload.
struct CachedListing<'a> {
    inner: &'a dyn McpList,
    selection: &'a Selection,
    cache: &'a Mutex<Option<(Selection, AppResult<String>)>>,
}

impl McpList for CachedListing<'_> {
    fn list(&self, profile: &Profile, project: Option<&Path>) -> AppResult<String> {
        if let Some((selection, listing)) = self.cache.lock_unpoisoned().as_ref()
            && selection == self.selection
        {
            return listing.clone();
        }
        let listing = self.inner.list(profile, project);
        *self.cache.lock_unpoisoned() = Some((self.selection.clone(), listing.clone()));
        listing
    }
}

/// What the profile's `.claude.json` keeps for `project`; the User source reports a broken file.
fn project_state(profile: &Profile, project: &Path) -> Option<Map<String, Value>> {
    let text = fs::read_to_string(profile.global_config()).ok()?;
    let mut global: Map<String, Value> = serde_json::from_str(&text).ok()?;
    match global
        .get_mut("projects")?
        .as_object_mut()?
        .remove(project.to_string_lossy().as_ref())?
    {
        Value::Object(state) => Some(state),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::environment::{EnvItem, ItemState};
    use crate::scan::{ItemType, Source};
    use crate::test_support::demo::{DemoWorld, seed};
    use crate::test_support::fakes::StandInMcpList;
    use crate::test_support::temp_config_dir;

    const CORE: u32 = 16_000;

    struct Demo {
        _dir: tempfile::TempDir,
        world: DemoWorld,
    }

    fn demo() -> Demo {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        Demo { _dir: dir, world }
    }

    impl Demo {
        fn selection(&self, project: Option<PathBuf>) -> Selection {
            Selection {
                profile: self.world.default_profile().dir().to_path_buf(),
                project,
            }
        }

        fn state(&self, project: Option<PathBuf>) -> EnvironmentState {
            EnvironmentState::new(self.selection(project))
        }

        fn read(&self, state: &EnvironmentState) -> Environment {
            state.environment(self.world.paths(), &StandInMcpList, CORE)
        }
    }

    fn item<'a>(environment: &'a Environment, item_type: ItemType, slug: &str) -> &'a EnvItem {
        environment
            .items
            .iter()
            .find(|item| item.item_type == item_type && item.slug == slug)
            .unwrap_or_else(|| panic!("no {item_type:?} `{slug}`"))
    }

    fn server_state(environment: &Environment, slug: &str) -> ItemState {
        item(environment, ItemType::McpServer, slug).state
    }

    struct Listing(Mutex<Vec<&'static str>>);

    impl Listing {
        fn new(lines: &[&'static str]) -> Self {
            Self(Mutex::new(lines.to_vec()))
        }

        fn set(&self, lines: &[&'static str]) {
            *self.0.lock().unwrap() = lines.to_vec();
        }
    }

    impl McpList for Listing {
        fn list(&self, _profile: &Profile, _project: Option<&Path>) -> AppResult<String> {
            Ok(format!(
                "Checking MCP server health...\n\n{}\n",
                self.0.lock().unwrap().join("\n")
            ))
        }
    }

    const ALPHA: &str = "alpha: npx alpha-mcp - ✓ Connected";
    const BETA: &str = "beta: npx beta-mcp - ✓ Connected";

    fn connectors(environment: &Environment) -> Vec<&str> {
        environment
            .items
            .iter()
            .filter(|item| item.source == Source::Connectors)
            .map(|item| item.slug.as_str())
            .collect()
    }

    fn read_with(demo: &Demo, state: &EnvironmentState, listing: &Listing) -> Environment {
        state.environment(demo.world.paths(), listing, CORE)
    }

    #[test]
    fn northwinds_project_server_is_approved_by_its_settings_and_loads() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));

        let environment = demo.read(&state);

        assert_eq!(
            environment.project.as_ref().unwrap().name,
            "northwind-notes"
        );
        assert_eq!(server_state(&environment, "notes-index"), ItemState::Active);
    }

    #[test]
    fn acmes_project_servers_wait_for_approval_while_its_local_and_user_servers_load() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));

        let environment = demo.read(&state);

        assert_eq!(
            server_state(&environment, "acme-db"),
            ItemState::NeedsApproval
        );
        assert_eq!(
            server_state(&environment, "api-docs"),
            ItemState::NeedsApproval
        );
        assert_eq!(server_state(&environment, "scratch-db"), ItemState::Active);
        assert_eq!(server_state(&environment, "docs-search"), ItemState::Active);
    }

    #[test]
    fn the_demo_settings_choose_the_opus_model_and_the_concise_output_style() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));

        let environment = demo.read(&state);

        assert_eq!(environment.model.as_deref(), Some("opus"));
        assert_eq!(environment.output_style.as_deref(), Some("Concise"));
        let style = environment
            .items
            .iter()
            .find(|item| item.item_type == ItemType::OutputStyle)
            .unwrap();
        assert_eq!(style.state, ItemState::Active);
    }

    #[test]
    fn the_work_profile_has_its_own_model_and_no_output_style() {
        let demo = demo();
        let state = EnvironmentState::new(Selection {
            profile: demo.world.work_profile().dir().to_path_buf(),
            project: None,
        });

        let environment = demo.read(&state);

        assert_eq!(environment.profile.name, "Work");
        assert!(!environment.profile.is_default);
        assert_eq!(environment.project, None);
        assert_eq!(environment.model.as_deref(), Some("sonnet"));
        assert_eq!(environment.output_style, None);
    }

    #[test]
    fn the_totals_carry_the_core_share_it_is_asked_for() {
        let demo = demo();
        let state = demo.state(None);

        let environment = state.environment(demo.world.paths(), &StandInMcpList, 2_000);

        assert_eq!(environment.totals.core, 2_000);
        assert!(environment.totals.every_session > 2_000);
    }

    #[test]
    fn selecting_reports_whether_the_environment_differs() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));

        assert!(!state.select(demo.selection(Some(demo.world.northwind()))));
        assert!(state.select(demo.selection(Some(demo.world.acme()))));
        assert!(!state.select(demo.selection(Some(demo.world.acme()))));
        assert!(state.select(demo.selection(None)));
        assert_eq!(state.selection(), demo.selection(None));
    }

    #[test]
    fn a_new_selection_shows_its_own_items() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        assert_eq!(
            server_state(&demo.read(&state), "notes-index"),
            ItemState::Active
        );

        state.select(demo.selection(Some(demo.world.acme())));
        let environment = demo.read(&state);

        assert_eq!(environment.project.as_ref().unwrap().name, "acme-api");
        assert_eq!(
            server_state(&environment, "acme-db"),
            ItemState::NeedsApproval
        );
        assert!(
            !environment
                .items
                .iter()
                .any(|item| item.slug == "notes-index")
        );
    }

    #[test]
    fn a_changed_file_shows_after_the_environment_is_invalidated() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        assert_eq!(
            server_state(&demo.read(&state), "acme-db"),
            ItemState::NeedsApproval
        );
        fs::write(
            demo.world.acme().join(".claude/settings.json"),
            r#"{ "enabledMcpjsonServers": ["acme-db"] }"#,
        )
        .unwrap();

        state.invalidate();
        let environment = demo.read(&state);

        assert_eq!(server_state(&environment, "acme-db"), ItemState::Active);
        assert_eq!(
            server_state(&environment, "api-docs"),
            ItemState::NeedsApproval
        );
    }

    #[test]
    fn the_last_scan_is_reused_until_something_invalidates_it() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        demo.read(&state);
        fs::write(
            demo.world.acme().join(".claude/settings.json"),
            r#"{ "enableAllProjectMcpServers": true }"#,
        )
        .unwrap();

        let environment = demo.read(&state);

        assert_eq!(
            server_state(&environment, "acme-db"),
            ItemState::NeedsApproval
        );
    }

    #[test]
    fn the_profiles_claude_json_can_approve_a_project_server() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        let config_path = demo.world.default_profile().global_config();
        let mut config: Value =
            serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
        let acme = demo.world.acme().to_string_lossy().into_owned();
        config["projects"][&acme]["enabledMcpjsonServers"] = json!(["api-docs"]);
        fs::write(&config_path, config.to_string()).unwrap();

        let environment = demo.read(&state);

        assert_eq!(server_state(&environment, "api-docs"), ItemState::Active);
        assert_eq!(
            server_state(&environment, "acme-db"),
            ItemState::NeedsApproval
        );
    }

    #[test]
    fn an_unreadable_claude_json_leaves_the_project_servers_unapproved() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        fs::write(demo.world.default_profile().global_config(), "not json").unwrap();

        let environment = demo.read(&state);

        assert_eq!(
            server_state(&environment, "acme-db"),
            ItemState::NeedsApproval
        );
        assert_eq!(
            server_state(&environment, "api-docs"),
            ItemState::NeedsApproval
        );
    }

    #[test]
    fn the_server_listing_survives_file_changes_and_reload_asks_again() {
        let demo = demo();
        let state = demo.state(None);
        let listing = Listing::new(&[ALPHA]);
        assert_eq!(connectors(&read_with(&demo, &state, &listing)), ["alpha"]);
        listing.set(&[ALPHA, BETA]);

        state.invalidate();
        let after_files_changed = read_with(&demo, &state, &listing);
        state.reload();
        let after_reload = read_with(&demo, &state, &listing);

        assert_eq!(connectors(&after_files_changed), ["alpha"]);
        assert_eq!(connectors(&after_reload), ["alpha", "beta"]);
    }

    #[test]
    fn with_scan_hands_over_the_same_environment_with_its_scan_and_selection() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        let expected = demo.read(&state);

        let (environment, scanned_ids, selection) = state.with_scan(
            demo.world.paths(),
            &StandInMcpList,
            CORE,
            |environment, scan, selection| {
                (
                    environment,
                    scan.items
                        .iter()
                        .map(|item| item.id.clone())
                        .collect::<Vec<_>>(),
                    selection.clone(),
                )
            },
        );

        assert_eq!(environment, expected);
        assert_eq!(
            scanned_ids,
            expected
                .items
                .iter()
                .map(|item| item.id.clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(selection, demo.selection(Some(demo.world.northwind())));
    }

    #[test]
    fn with_context_resolves_to_the_environment_with_scan_hands_over() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        let expected = demo.read(&state);

        let (environment, context, selection) = state.with_context(
            demo.world.paths(),
            &StandInMcpList,
            CORE,
            |scan, context, selection| (resolve(scan, context), context.clone(), selection.clone()),
        );

        assert_eq!(environment, expected);
        assert_eq!(context.core_tokens, CORE);
        assert_eq!(
            context
                .project
                .as_ref()
                .map(|project| project.name.as_str()),
            Some("northwind-notes")
        );
        assert_eq!(context.profile, expected.profile);
        assert_eq!(selection, demo.selection(Some(demo.world.northwind())));
    }

    #[test]
    fn with_context_reuses_the_scan_until_something_invalidates_it() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        let scanned = |state: &EnvironmentState| {
            state.with_context(
                demo.world.paths(),
                &StandInMcpList,
                CORE,
                |scan, context, _| resolve(scan, context),
            )
        };
        scanned(&state);
        fs::write(
            demo.world.acme().join(".claude/settings.json"),
            r#"{ "enabledMcpjsonServers": ["acme-db"] }"#,
        )
        .unwrap();

        let before = scanned(&state);
        state.invalidate();
        let after = scanned(&state);

        assert_eq!(server_state(&before, "acme-db"), ItemState::NeedsApproval);
        assert_eq!(server_state(&after, "acme-db"), ItemState::Active);
    }

    #[test]
    fn a_new_selection_asks_for_the_server_listing_again() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        let listing = Listing::new(&[ALPHA]);
        assert_eq!(connectors(&read_with(&demo, &state, &listing)), ["alpha"]);
        listing.set(&[ALPHA, BETA]);

        state.select(demo.selection(Some(demo.world.acme())));

        assert_eq!(
            connectors(&read_with(&demo, &state, &listing)),
            ["alpha", "beta"]
        );
    }
}
