//! Which sources the session preview leaves out or turns on: one place for the view, the Preview menu and the
//! palette. Transient: nothing is written and nothing is saved.

use std::sync::Mutex;

use serde::Serialize;
use ts_rs::TS;

use super::{PreviewLayer, layers};
use crate::environment::Environment;
use crate::error::{AppError, AppResult};
use crate::lock::MutexExt;

#[derive(Serialize, TS, Debug, Clone, Default, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PreviewSwitches {
    /// Source keys left out of the preview.
    pub off: Vec<String>,
    /// Plugin keys turned on in the preview although the environment has them off.
    pub on: Vec<String>,
}

impl PreviewSwitches {
    pub fn is_empty(&self) -> bool {
        self.off.is_empty() && self.on.is_empty()
    }

    /// Flips `key` in the preview: a plugin that is turned off goes into `on`, any other source into `off`.
    pub fn toggle(&mut self, key: &str, layers: &[PreviewLayer]) {
        let turned_off = layers
            .iter()
            .any(|layer| layer.key == key && layer.turned_off);
        let (flipped, other) = if turned_off {
            (&mut self.on, &mut self.off)
        } else {
            (&mut self.off, &mut self.on)
        };
        other.retain(|known| known != key);
        if flipped.iter().any(|known| known == key) {
            flipped.retain(|known| known != key);
        } else {
            flipped.push(key.into());
        }
    }

    /// Drops switches no layer can show.
    pub fn keep_only(&mut self, layers: &[PreviewLayer]) {
        let has = |key: &String, turned_off: bool| {
            layers
                .iter()
                .any(|layer| layer.key == *key && layer.turned_off == turned_off)
        };
        self.off.retain(|key| has(key, false));
        self.on.retain(|key| has(key, true));
    }
}

/// The preview's switches and the sources the Preview menu lists, as the last resolve saw them.
#[derive(Default)]
pub struct PreviewState {
    switches: Mutex<PreviewSwitches>,
    layers: Mutex<Vec<PreviewLayer>>,
}

impl PreviewState {
    pub fn switches(&self) -> PreviewSwitches {
        self.switches.lock_unpoisoned().clone()
    }

    pub fn layers(&self) -> Vec<PreviewLayer> {
        self.layers.lock_unpoisoned().clone()
    }

    /// Flips the source `key` in the preview of `environment`; true when the switches changed. Refused for a key
    /// no layer has.
    pub fn include(&self, key: &str, environment: &Environment) -> AppResult<bool> {
        let mut switches = self.switches.lock_unpoisoned();
        if !layers(environment, &switches)
            .iter()
            .any(|layer| layer.key == key)
        {
            return Err(AppError::NotFound(format!(
                "No source “{key}” in the session preview."
            )));
        }
        Ok(self.apply(&mut switches, environment, |switches, layers| {
            switches.toggle(key, layers)
        }))
    }

    /// Puts every source back as `environment` has it; true when the switches changed.
    pub fn reset(&self, environment: &Environment) -> bool {
        let mut switches = self.switches.lock_unpoisoned();
        self.apply(&mut switches, environment, |switches, _| {
            *switches = PreviewSwitches::default()
        })
    }

    /// Follows a changed `environment`: keeps only the switches it can show; true when some went.
    pub fn follow(&self, environment: &Environment) -> bool {
        let mut switches = self.switches.lock_unpoisoned();
        self.apply(&mut switches, environment, |_, _| {})
    }

    /// Applies `change` to the switches with the layers they had, prunes them and keeps the new layers.
    fn apply(
        &self,
        switches: &mut PreviewSwitches,
        environment: &Environment,
        change: impl FnOnce(&mut PreviewSwitches, &[PreviewLayer]),
    ) -> bool {
        let before = switches.clone();
        let shown = layers(environment, switches);
        change(switches, &shown);
        switches.keep_only(&shown);
        *self.layers.lock_unpoisoned() = layers(environment, switches);
        *switches != before
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::environment::{ProfileInfo, ResolveContext, resolve};
    use crate::list::Icon;
    use crate::scan::{Item, ItemType, PluginInfo, Scan, Source};

    const PLUGIN_KEY: &str = "plugin:review-kit@example-tools";

    fn keys(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|key| key.to_string()).collect()
    }

    fn switches(off: &[&str], on: &[&str]) -> PreviewSwitches {
        PreviewSwitches {
            off: keys(off),
            on: keys(on),
        }
    }

    fn layer(key: &str, turned_off: bool) -> PreviewLayer {
        PreviewLayer {
            key: key.into(),
            label: key.into(),
            icon: Icon::User,
            amount: "0".into(),
            on: false,
            turned_off,
            switched: false,
            hint: String::new(),
        }
    }

    fn layer_list() -> Vec<PreviewLayer> {
        vec![layer("user", false), layer(PLUGIN_KEY, true)]
    }

    fn with_body(item: Item, body: &str) -> Item {
        Item {
            body: body.into(),
            ..item
        }
    }

    /// User and project rules, and a skill of a plugin that is turned off.
    fn environment() -> Environment {
        let plugin = Source::Plugin {
            id: "review-kit@example-tools".into(),
        };
        let item = |source: Source, item_type: ItemType, slug: &str| {
            Item::new(source, item_type, slug, slug.into(), slug.into())
        };
        let mut scan = Scan {
            items: vec![
                with_body(
                    item(Source::User, ItemType::Rule, "style"),
                    "Use tabs everywhere.",
                ),
                with_body(
                    item(Source::Project, ItemType::Rule, "api"),
                    "Keep handlers small.",
                ),
                Item {
                    description: "Walk through the checklist".into(),
                    ..item(plugin, ItemType::Skill, "checklist")
                },
            ],
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        };
        scan.plugins.push(PluginInfo {
            id: "review-kit@example-tools".into(),
            name: "review-kit".into(),
            root: "/w/home/.claude/plugins/review-kit".into(),
            enabled: false,
            version: None,
            description: None,
            marketplace: "example-tools".into(),
            marketplace_source: None,
            scope: None,
            switches: Vec::new(),
        });
        resolved(&scan)
    }

    fn resolved(scan: &Scan) -> Environment {
        let paths = ClaudePaths::in_world(std::path::Path::new("/w"));
        resolve(
            scan,
            &ResolveContext {
                profile: ProfileInfo::new(&paths, &paths.default_profile()),
                project: None,
                budget: 100.into(),
                observed: None,
                project_state: None,
            },
        )
    }

    /// `(key, on, switched)` of the stored layers, by key.
    fn states(state: &PreviewState) -> Vec<(String, bool, bool)> {
        let mut found: Vec<(String, bool, bool)> = state
            .layers()
            .into_iter()
            .map(|layer| (layer.key, layer.on, layer.switched))
            .collect();
        found.sort();
        found
    }

    #[test]
    fn switches_are_empty_only_without_off_and_on_keys() {
        for (value, empty) in [
            (switches(&[], &[]), true),
            (switches(&["user"], &[]), false),
            (switches(&[], &[PLUGIN_KEY]), false),
        ] {
            assert_eq!(value.is_empty(), empty, "{value:?}");
        }
    }

    #[test]
    fn toggling_a_source_adds_it_to_off_and_toggling_again_removes_it() {
        let layers = layer_list();
        let mut value = PreviewSwitches::default();

        value.toggle("user", &layers);
        assert_eq!(value, switches(&["user"], &[]));

        value.toggle("user", &layers);
        assert_eq!(value, PreviewSwitches::default());
    }

    #[test]
    fn toggling_a_turned_off_plugin_adds_it_to_on_and_toggling_again_removes_it() {
        let layers = layer_list();
        let mut value = PreviewSwitches::default();

        value.toggle(PLUGIN_KEY, &layers);
        assert_eq!(value, switches(&[], &[PLUGIN_KEY]));

        value.toggle(PLUGIN_KEY, &layers);
        assert_eq!(value, PreviewSwitches::default());
    }

    #[test]
    fn a_key_switched_the_other_way_moves_over_and_other_keys_stay() {
        let layers = layer_list();
        let mut turned_on = switches(&[PLUGIN_KEY, "project"], &[]);
        turned_on.toggle(PLUGIN_KEY, &layers);
        assert_eq!(turned_on, switches(&["project"], &[PLUGIN_KEY]));

        let mut left_out = switches(&[], &["user", "project"]);
        left_out.toggle("user", &layers);
        assert_eq!(left_out, switches(&["user"], &["project"]));
    }

    #[test]
    fn keep_only_drops_switches_the_layers_cannot_show() {
        let mut value = switches(&["user", PLUGIN_KEY, "gone"], &["user", PLUGIN_KEY, "gone"]);

        value.keep_only(&layer_list());

        assert_eq!(value, switches(&["user"], &[PLUGIN_KEY]));
    }

    #[test]
    fn switches_serialize_with_the_names_the_page_reads() {
        assert_eq!(
            serde_json::to_value(switches(&["user"], &[PLUGIN_KEY])).unwrap(),
            json!({ "off": ["user"], "on": [PLUGIN_KEY] })
        );
    }

    #[test]
    fn including_a_key_no_layer_has_is_not_found_and_changes_nothing() {
        let state = PreviewState::default();

        let err = state.include("plugin:gone@example-tools", &environment());

        assert!(matches!(err, Err(AppError::NotFound(_))));
        assert!(state.switches().is_empty());
        assert_eq!(state.layers(), Vec::new());
    }

    #[test]
    fn including_a_source_twice_leaves_it_out_and_puts_it_back_each_time_as_a_change() {
        let state = PreviewState::default();
        let environment = environment();

        let first = state.include("user", &environment).unwrap();
        let after_first = state.switches();
        let second = state.include("user", &environment).unwrap();

        assert!(first);
        assert_eq!(after_first, switches(&["user"], &[]));
        assert!(second);
        assert!(state.switches().is_empty());
    }

    #[test]
    fn including_a_turned_off_plugin_turns_it_on_in_the_preview() {
        let state = PreviewState::default();

        let changed = state.include(PLUGIN_KEY, &environment()).unwrap();

        assert!(changed);
        assert_eq!(state.switches(), switches(&[], &[PLUGIN_KEY]));
    }

    #[test]
    fn the_stored_layers_follow_every_include() {
        let state = PreviewState::default();
        let environment = environment();

        state.include("project", &environment).unwrap();
        assert_eq!(
            states(&state),
            [
                (PLUGIN_KEY.to_string(), false, false),
                ("project".to_string(), false, true),
                ("user".to_string(), true, false),
            ]
        );

        state.include(PLUGIN_KEY, &environment).unwrap();
        assert_eq!(
            states(&state),
            [
                (PLUGIN_KEY.to_string(), true, true),
                ("project".to_string(), false, true),
                ("user".to_string(), true, false),
            ]
        );
    }

    #[test]
    fn reset_clears_the_switches_and_reports_a_change_only_when_there_were_some() {
        let state = PreviewState::default();
        let environment = environment();
        state.include("user", &environment).unwrap();
        state.include(PLUGIN_KEY, &environment).unwrap();

        let first = state.reset(&environment);
        let second = state.reset(&environment);

        assert!(first);
        assert!(!second);
        assert!(state.switches().is_empty());
        assert!(state.layers().iter().all(|layer| !layer.switched));
    }

    #[test]
    fn reset_stores_the_layers_even_before_anything_was_switched() {
        let state = PreviewState::default();

        assert!(!state.reset(&environment()));

        assert_eq!(state.layers().len(), 3);
    }

    #[test]
    fn follow_prunes_stale_switches_and_keeps_the_ones_the_environment_shows() {
        let state = PreviewState::default();
        let environment = environment();
        state.include("user", &environment).unwrap();
        let empty = resolved(&Scan {
            items: Vec::new(),
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        });

        assert!(!state.follow(&environment));
        assert_eq!(state.switches(), switches(&["user"], &[]));
        assert!(state.follow(&empty));
        assert!(state.switches().is_empty());
        assert_eq!(state.layers(), Vec::new());
    }
}
