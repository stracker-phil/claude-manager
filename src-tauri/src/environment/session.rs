//! The open environment: the selection and the scans of the last few selections (dropped when files change). One
//! scan runs per selection at a time; readers that need it meanwhile wait for it. Switching back to a selection
//! shows its kept scan at once and checks it in the background (`revalidate`), since the watcher only watches the
//! open environment's folders.

use std::collections::HashSet;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value};

use super::listings::{ListingClaim, Listings};
use super::profiles::ProfileInfo;
use super::recent::Recent;
use super::selection::{ProjectInfo, Selection};
use super::watcher::EnvWatch;
use super::{Environment, ResolveContext, resolve};
use crate::claude_paths::{ClaudePaths, Profile};
use crate::connectors::McpList;
use crate::cost::Budget;
use crate::error::AppError;
use crate::lock::MutexExt;
use crate::scan::{self, Scan};
use crate::sessions::{LogCache, Observed};

/// How many selections keep their scan; switching back to one of them needs no scan.
pub const KEPT_SNAPSHOTS: usize = 8;

/// One scan and what resolving needs from outside it.
#[derive(Clone, PartialEq)]
struct Snapshot {
    scan: Scan,
    project_state: Option<Map<String, Value>>,
    /// What the latest session logs say, read with the scan.
    observed: Option<Observed>,
}

struct Current {
    selection: Selection,
    snapshots: Recent<Selection, Arc<Snapshot>>,
    /// The selections being scanned; readers of them wait for that scan.
    scanning: HashSet<Selection>,
    /// Counts invalidations, so a scan that started before one isn't kept.
    generation: u64,
}

pub struct EnvironmentState {
    current: Mutex<Current>,
    /// Signalled whenever a scan ends.
    scanned: Condvar,
    listings: Listings,
    /// The session logs read so far.
    pub logs: LogCache,
    watch: Mutex<Option<EnvWatch>>,
}

/// A running scan of one selection; its end, however it ends, wakes the readers waiting for it.
struct ScanSlot<'a> {
    state: &'a EnvironmentState,
    selection: Selection,
}

impl Drop for ScanSlot<'_> {
    fn drop(&mut self) {
        self.state
            .current
            .lock_unpoisoned()
            .scanning
            .remove(&self.selection);
        self.state.scanned.notify_all();
    }
}

impl EnvironmentState {
    pub fn new(selection: Selection) -> Self {
        Self {
            current: Mutex::new(Current {
                selection,
                snapshots: Recent::new(KEPT_SNAPSHOTS),
                scanning: HashSet::new(),
                generation: 0,
            }),
            scanned: Condvar::new(),
            listings: Listings::default(),
            logs: LogCache::default(),
            watch: Mutex::default(),
        }
    }

    pub fn selection(&self) -> Selection {
        self.current.lock_unpoisoned().selection.clone()
    }

    /// Opens `selection`; whether it differs from the open one. Its kept scan, if any, is shown at once.
    pub fn select(&self, selection: Selection) -> bool {
        let mut current = self.current.lock_unpoisoned();
        if current.selection == selection {
            return false;
        }
        current.selection = selection;
        true
    }

    /// Whether the open selection has a kept scan (which `revalidate` checks).
    pub fn is_scanned(&self) -> bool {
        let current = self.current.lock_unpoisoned();
        current.snapshots.contains(&current.selection)
    }

    /// Files changed: every kept scan is dropped and the next read scans again.
    pub fn invalidate(&self) {
        let mut current = self.current.lock_unpoisoned();
        current.snapshots.clear();
        current.generation += 1;
    }

    /// Reload: scans again and forgets every `claude mcp list` answer.
    pub fn reload(&self) {
        self.listings.clear();
        self.invalidate();
    }

    /// Replaces the watcher; `None` stops watching.
    pub fn set_watch(&self, watch: Option<EnvWatch>) {
        *self.watch.lock_unpoisoned() = watch;
    }

    /// Scans the open selection again (blocking) and replaces its kept scan when the files changed meanwhile;
    /// whether it did. Files of a selection that wasn't open aren't watched.
    pub fn revalidate(&self, paths: &ClaudePaths) -> bool {
        let (selection, kept, generation) = {
            let mut current = self.current.lock_unpoisoned();
            let selection = current.selection.clone();
            let Some(kept) = current.snapshots.get(&selection) else {
                return false;
            };
            (selection, kept, current.generation)
        };
        let fresh = self.scan(paths, &selection);
        if fresh == *kept {
            return false;
        }
        let mut current = self.current.lock_unpoisoned();
        let unchanged = current
            .snapshots
            .get(&selection)
            .is_some_and(|snapshot| Arc::ptr_eq(&snapshot, &kept));
        if current.generation != generation || !unchanged {
            return false;
        }
        current.snapshots.keep(selection.clone(), Arc::new(fresh));
        current.selection == selection
    }

    /// A claim to ask `claude mcp list` for the open selection; `None` when its answer is kept or on its way.
    pub fn claim_listing(&self) -> Option<ListingClaim> {
        self.listings.claim(&self.selection())
    }

    /// Asks `mcp` for the servers of `claim`'s selection (blocking; it can take seconds) and keeps the answer;
    /// whether the open environment gained its Connectors. Not after a Reload since the claim.
    pub fn list_connectors(
        &self,
        paths: &ClaudePaths,
        mcp: &dyn McpList,
        claim: ListingClaim,
    ) -> bool {
        let selection = claim.selection.clone();
        let profile = selection.profile(paths);
        let listing = panic::catch_unwind(AssertUnwindSafe(|| {
            mcp.list(&profile, selection.project.as_deref())
        }))
        .unwrap_or_else(|_| Err(AppError::Internal("`claude mcp list` failed".into())));
        if !self.listings.finish(claim, listing.clone()) {
            return false;
        }
        let mut current = self.current.lock_unpoisoned();
        if current.scanning.contains(&selection) {
            // That scan may have missed the answer; the next read scans again.
            current.generation += 1;
        }
        if let Some(kept) = current.snapshots.get(&selection) {
            let mut snapshot = Snapshot::clone(&kept);
            snapshot.scan.add_connectors(listing);
            current
                .snapshots
                .keep(selection.clone(), Arc::new(snapshot));
        }
        current.selection == selection
    }

    /// The open environment, resolved; scans the files (blocking) when no scan of it is kept.
    pub fn environment(&self, paths: &ClaudePaths, budget: impl Into<Budget>) -> Environment {
        self.with_scan(paths, budget, |environment, _, _| environment)
    }

    /// Runs `view` on the open environment, the scan it was resolved from and the selection; scans the files
    /// (blocking) when no scan of it is kept.
    pub fn with_scan<R>(
        &self,
        paths: &ClaudePaths,
        budget: impl Into<Budget>,
        view: impl FnOnce(Environment, &Scan, &Selection) -> R,
    ) -> R {
        self.with_context(paths, budget, |scan, context, selection| {
            view(resolve(scan, context), scan, selection)
        })
    }

    /// Runs `view` on the open environment's scan, what resolving it needs and the selection, for views that
    /// resolve it differently (the session preview with sources switched off); scans the files (blocking) when
    /// no scan of it is kept.
    pub fn with_context<R>(
        &self,
        paths: &ClaudePaths,
        budget: impl Into<Budget>,
        view: impl FnOnce(&Scan, &ResolveContext, &Selection) -> R,
    ) -> R {
        let (selection, snapshot) = self.open_snapshot(paths);
        let profile = selection.profile(paths);
        let context = ResolveContext {
            profile: ProfileInfo::new(paths, &profile),
            project: selection
                .project
                .as_deref()
                .map(|root| ProjectInfo::new(paths, root)),
            budget: budget.into(),
            observed: snapshot.observed.clone(),
            project_state: snapshot.project_state.clone(),
        };
        view(&snapshot.scan, &context, &selection)
    }

    /// The open selection and its scan: the kept one, the one another reader is running, or a new one.
    fn open_snapshot(&self, paths: &ClaudePaths) -> (Selection, Arc<Snapshot>) {
        let mut current = self.current.lock_unpoisoned();
        loop {
            let selection = current.selection.clone();
            if let Some(snapshot) = current.snapshots.get(&selection) {
                return (selection, snapshot);
            }
            if current.scanning.contains(&selection) {
                current = self.wait_for_scan(current);
                continue;
            }
            current.scanning.insert(selection.clone());
            let generation = current.generation;
            drop(current);
            let slot = ScanSlot {
                state: self,
                selection: selection.clone(),
            };
            let fresh = Arc::new(self.scan(paths, &selection));
            {
                let mut current = self.current.lock_unpoisoned();
                if current.generation == generation {
                    current.snapshots.keep(selection.clone(), fresh.clone());
                }
            }
            drop(slot);
            return (selection, fresh);
        }
    }

    fn wait_for_scan<'a>(&self, current: MutexGuard<'a, Current>) -> MutexGuard<'a, Current> {
        self.scanned
            .wait(current)
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The files of `selection`, with the Connectors when `claude mcp list` already answered for it.
    fn scan(&self, paths: &ClaudePaths, selection: &Selection) -> Snapshot {
        let target = selection.target(paths);
        let mut scan = scan::scan(&target);
        if let Some(listing) = self.listings.get(selection) {
            scan.add_connectors(listing);
        }
        Snapshot {
            scan,
            project_state: selection
                .project
                .as_deref()
                .and_then(|root| project_state(&target.profile, root)),
            observed: self
                .logs
                .observe(&target.profile, selection.project.as_deref()),
        }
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
    use std::thread;

    use serde_json::json;

    use super::*;
    use crate::environment::{EnvItem, ItemState};
    use crate::error::AppResult;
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
            read_with(self, state, &StandInMcpList)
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
    /// The built-in Chrome server, which the file scan lists before `claude mcp list` answers.
    const CHROME: &str = "claude-in-chrome";
    const CLAUDE_AI: [&str; 4] = [
        "claude.ai Example Calendar",
        "claude.ai Example Drive",
        "claude.ai Example Wiki",
        "claude.ai Example Mail",
    ];

    fn connectors(environment: &Environment) -> Vec<&str> {
        environment
            .items
            .iter()
            .filter(|item| item.source == Source::Connectors)
            .map(|item| item.slug.as_str())
            .collect()
    }

    /// The open environment once `listing` answered for it.
    fn read_with(demo: &Demo, state: &EnvironmentState, listing: &dyn McpList) -> Environment {
        if let Some(claim) = state.claim_listing() {
            state.list_connectors(demo.world.paths(), listing, claim);
        }
        state.environment(demo.world.paths(), CORE)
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

        let environment = state.environment(demo.world.paths(), 2_000);

        assert_eq!(environment.totals.core, 2_000);
        assert!(environment.totals.every_session > 2_000);
    }

    #[test]
    fn a_project_with_session_logs_measures_the_core_instead_of_taking_the_setting() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));

        let (observed, measured_core) =
            state.with_context(demo.world.paths(), 2_000, |scan, context, _| {
                let environment = resolve(scan, context);
                (context.observed.clone().unwrap(), environment.totals.core)
            });

        let core = observed.core_tokens.unwrap();
        assert!(core > 2_000);
        assert_eq!(measured_core, core);
    }

    #[test]
    fn a_selection_without_a_project_keeps_the_core_setting() {
        let demo = demo();
        let state = demo.state(None);

        let core = state.with_context(demo.world.paths(), 2_000, |_, context, _| {
            context.observed.as_ref().unwrap().core_tokens
        });

        assert_eq!(core, None);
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
        assert_eq!(
            connectors(&read_with(&demo, &state, &listing)),
            [CHROME, "alpha"]
        );
        listing.set(&[ALPHA, BETA]);

        state.invalidate();
        let after_files_changed = read_with(&demo, &state, &listing);
        state.reload();
        let after_reload = read_with(&demo, &state, &listing);

        assert_eq!(connectors(&after_files_changed), [CHROME, "alpha"]);
        assert_eq!(connectors(&after_reload), [CHROME, "alpha", "beta"]);
    }

    #[test]
    fn with_scan_hands_over_the_same_environment_with_its_scan_and_selection() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        let expected = demo.read(&state);

        let (environment, scanned_ids, selection) =
            state.with_scan(demo.world.paths(), CORE, |environment, scan, selection| {
                (
                    environment,
                    scan.items
                        .iter()
                        .map(|item| item.id.clone())
                        .collect::<Vec<_>>(),
                    selection.clone(),
                )
            });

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

        let (environment, context, selection) =
            state.with_context(demo.world.paths(), CORE, |scan, context, selection| {
                (resolve(scan, context), context.clone(), selection.clone())
            });

        assert_eq!(environment, expected);
        assert_eq!(context.budget.core_tokens, CORE);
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
            state.with_context(demo.world.paths(), CORE, |scan, context, _| {
                resolve(scan, context)
            })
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

    fn pending_read(demo: &Demo, state: &EnvironmentState) -> Environment {
        state.environment(demo.world.paths(), CORE)
    }

    fn set_user_model(demo: &Demo, model: &str) {
        fs::write(
            demo.world.default_profile().settings(),
            json!({ "model": model }).to_string(),
        )
        .unwrap();
    }

    fn model_of(demo: &Demo, state: &EnvironmentState, project: Option<PathBuf>) -> Option<String> {
        state.select(demo.selection(project));
        pending_read(demo, state).model
    }

    fn connector_states(environment: &Environment) -> Vec<(&str, ItemState)> {
        environment
            .items
            .iter()
            .filter(|item| item.source == Source::Connectors)
            .map(|item| (item.slug.as_str(), item.state))
            .collect()
    }

    #[test]
    fn only_connected_connectors_load_and_acme_api_switches_the_drive_connector_off() {
        let demo = demo();
        let acme = demo.read(&demo.state(Some(demo.world.acme())));
        let northwind = demo.read(&demo.state(Some(demo.world.northwind())));

        assert_eq!(
            connector_states(&acme),
            [
                (CHROME, ItemState::Active),
                (CLAUDE_AI[0], ItemState::Unavailable),
                (CLAUDE_AI[1], ItemState::Disabled),
                (CLAUDE_AI[2], ItemState::Unavailable),
                (CLAUDE_AI[3], ItemState::Unavailable),
            ]
        );
        assert_eq!(
            connector_states(&northwind),
            [
                (CHROME, ItemState::Active),
                (CLAUDE_AI[0], ItemState::Unavailable),
                (CLAUDE_AI[1], ItemState::Active),
                (CLAUDE_AI[2], ItemState::Unavailable),
                (CLAUDE_AI[3], ItemState::Unavailable),
            ]
        );
    }

    #[test]
    fn the_items_of_the_turned_off_demo_plugin_are_listed_off_with_the_reason_and_do_not_count() {
        let demo = demo();
        let environment = demo.read(&demo.state(None));

        let dev: Vec<&EnvItem> = environment
            .items
            .iter()
            .filter(|item| {
                matches!(&item.source, Source::Plugin { id } if id == crate::test_support::demo::DEV_PLUGIN_ID)
            })
            .collect();

        assert_eq!(dev.len(), 2);
        for item in dev {
            assert_eq!(item.state, ItemState::PluginDisabled, "{}", item.id);
            assert_eq!(
                item.state_reason.as_deref(),
                Some("Plugin turned off in User settings"),
                "{}",
                item.id
            );
        }
        let review_kit_loads = environment.items.iter().any(|item| {
            matches!(&item.source, Source::Plugin { id } if id == crate::test_support::demo::PLUGIN_ID)
                && item.state == ItemState::Active
        });
        assert!(review_kit_loads);
    }

    #[test]
    fn a_read_before_any_listing_shows_the_connectors_pending_with_only_the_built_in_chrome() {
        let demo = demo();
        let state = demo.state(None);

        let pending = pending_read(&demo, &state);
        let listed = demo.read(&state);

        assert!(pending.connectors_pending);
        assert_eq!(connectors(&pending), [CHROME]);
        assert!(!listed.connectors_pending);
        assert_eq!(
            connectors(&listed),
            [
                CHROME,
                CLAUDE_AI[0],
                CLAUDE_AI[1],
                CLAUDE_AI[2],
                CLAUDE_AI[3]
            ]
        );
        assert!(pending.totals.every_session < listed.totals.every_session);
    }

    #[test]
    fn listing_the_open_selections_connectors_reports_it_and_the_next_read_has_them_with_cost() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        let pending = pending_read(&demo, &state);
        let claim = state.claim_listing().unwrap();

        let gained = state.list_connectors(demo.world.paths(), &StandInMcpList, claim);

        assert!(gained);
        let environment = pending_read(&demo, &state);
        assert!(!environment.connectors_pending);
        assert_eq!(
            connectors(&environment),
            [
                CHROME,
                CLAUDE_AI[0],
                CLAUDE_AI[1],
                CLAUDE_AI[2],
                CLAUDE_AI[3]
            ]
        );
        assert!(environment.totals.every_session > pending.totals.every_session);
        assert_eq!(state.claim_listing(), None);
    }

    #[test]
    fn listing_a_selection_that_is_not_open_reports_false_and_it_has_them_when_reopened() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        pending_read(&demo, &state);
        let claim = state.claim_listing().unwrap();
        state.select(demo.selection(Some(demo.world.acme())));

        let gained = state.list_connectors(demo.world.paths(), &StandInMcpList, claim);
        state.select(demo.selection(Some(demo.world.northwind())));
        let reopened = pending_read(&demo, &state);

        assert!(!gained);
        assert!(!reopened.connectors_pending);
        assert_eq!(
            connectors(&reopened),
            [
                CHROME,
                CLAUDE_AI[0],
                CLAUDE_AI[1],
                CLAUDE_AI[2],
                CLAUDE_AI[3]
            ]
        );
    }

    #[test]
    fn a_claim_taken_before_a_reload_is_not_kept() {
        let demo = demo();
        let state = demo.state(None);
        let stale = state.claim_listing().unwrap();
        state.reload();

        let gained = state.list_connectors(demo.world.paths(), &StandInMcpList, stale);

        assert!(!gained);
        assert!(pending_read(&demo, &state).connectors_pending);
        assert!(state.claim_listing().is_some());
    }

    #[test]
    fn a_selection_whose_listing_is_kept_or_on_its_way_cannot_be_claimed_again() {
        let demo = demo();
        let state = demo.state(None);

        let claim = state.claim_listing();
        let second = state.claim_listing();

        assert!(claim.is_some());
        assert_eq!(second, None);
    }

    #[test]
    fn switching_back_to_a_selection_reuses_its_kept_scan_until_it_is_invalidated() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        assert_eq!(
            model_of(&demo, &state, Some(demo.world.acme())).as_deref(),
            Some("opus")
        );
        assert_eq!(
            model_of(&demo, &state, Some(demo.world.northwind())).as_deref(),
            Some("opus")
        );
        set_user_model(&demo, "haiku");

        let acme_again = model_of(&demo, &state, Some(demo.world.acme()));
        state.invalidate();
        let acme_after = model_of(&demo, &state, Some(demo.world.acme()));

        assert_eq!(acme_again.as_deref(), Some("opus"));
        assert_eq!(acme_after.as_deref(), Some("haiku"));
    }

    #[test]
    fn a_selection_whose_kept_scan_is_read_stays_kept_while_other_selections_are_scanned() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        pending_read(&demo, &state);

        for n in 0..KEPT_SNAPSHOTS {
            let other = demo.world.northwind().join(format!("copy-{n}"));
            fs::create_dir_all(&other).unwrap();
            state.select(demo.selection(Some(other)));
            pending_read(&demo, &state);
            state.select(demo.selection(Some(demo.world.acme())));
            pending_read(&demo, &state);
        }

        assert!(state.is_scanned());
    }

    #[test]
    fn a_selection_that_is_not_read_again_is_forgotten_after_enough_other_scans() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        pending_read(&demo, &state);

        for n in 0..KEPT_SNAPSHOTS {
            let other = demo.world.northwind().join(format!("copy-{n}"));
            fs::create_dir_all(&other).unwrap();
            state.select(demo.selection(Some(other)));
            pending_read(&demo, &state);
        }
        state.select(demo.selection(Some(demo.world.acme())));

        assert!(!state.is_scanned());
    }

    #[test]
    fn invalidating_drops_the_kept_scans_of_every_selection() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        model_of(&demo, &state, Some(demo.world.acme()));
        model_of(&demo, &state, Some(demo.world.northwind()));
        set_user_model(&demo, "haiku");

        state.invalidate();

        assert_eq!(
            model_of(&demo, &state, Some(demo.world.northwind())).as_deref(),
            Some("haiku")
        );
        assert_eq!(
            model_of(&demo, &state, Some(demo.world.acme())).as_deref(),
            Some("haiku")
        );
    }

    #[test]
    fn a_selection_is_scanned_once_its_environment_was_read() {
        let demo = demo();
        let state = demo.state(None);

        let before = state.is_scanned();
        pending_read(&demo, &state);
        let after = state.is_scanned();
        state.invalidate();

        assert!(!before);
        assert!(after);
        assert!(!state.is_scanned());
    }

    #[test]
    fn revalidating_reports_and_shows_a_change_made_to_the_files() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        pending_read(&demo, &state);
        set_user_model(&demo, "haiku");

        let changed = state.revalidate(demo.world.paths());

        assert!(changed);
        assert_eq!(pending_read(&demo, &state).model.as_deref(), Some("haiku"));
    }

    #[test]
    fn revalidating_unchanged_files_reports_nothing() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        let before = pending_read(&demo, &state);

        let changed = state.revalidate(demo.world.paths());

        assert!(!changed);
        assert_eq!(pending_read(&demo, &state), before);
    }

    #[test]
    fn revalidating_after_an_invalidation_has_nothing_to_check() {
        let demo = demo();
        let state = demo.state(Some(demo.world.acme()));
        pending_read(&demo, &state);
        set_user_model(&demo, "haiku");
        state.invalidate();

        assert!(!state.revalidate(demo.world.paths()));
    }

    #[test]
    fn many_concurrent_readers_get_identical_environments() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));

        let environments: Vec<Environment> = thread::scope(|scope| {
            let readers: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| state.environment(demo.world.paths(), CORE)))
                .collect();
            readers
                .into_iter()
                .map(|reader| reader.join().unwrap())
                .collect()
        });

        assert_eq!(environments.len(), 8);
        assert!(environments.iter().all(|e| *e == environments[0]));
        assert_eq!(environments[0], pending_read(&demo, &state));
    }

    #[test]
    fn a_new_selection_asks_for_the_server_listing_again() {
        let demo = demo();
        let state = demo.state(Some(demo.world.northwind()));
        let listing = Listing::new(&[ALPHA]);
        assert_eq!(
            connectors(&read_with(&demo, &state, &listing)),
            [CHROME, "alpha"]
        );
        listing.set(&[ALPHA, BETA]);

        state.select(demo.selection(Some(demo.world.acme())));

        assert_eq!(
            connectors(&read_with(&demo, &state, &listing)),
            [CHROME, "alpha", "beta"]
        );
    }
}
