//! Uninstall a plugin (ADR 0048): its install is cut from `installed_plugins.json`, its switch from the settings
//! file of the install's scope, and its folder goes to the Trash when it is a copy in the profile's plugin cache.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::OpsContext;
use super::super::source::{folder_files, folders_left, refuse_real};
use super::json_entry::{self, Key};
use crate::claude_paths::PluginPaths;
use crate::cost::CostContext;
use crate::edits::plan::{CostChange, Plan, PlannedFile, noted, removal_cost_of_all};
use crate::error::{AppError, AppResult};
use crate::scan::{PluginInfo, Source, install_for};

/// The plan that uninstalls the plugin `plugin_id` (`name@marketplace`) from the open profile.
pub fn plan(context: &OpsContext, plugin_id: &str) -> AppResult<Plan> {
    let detail = context.detail;
    refuse_real(detail.paths)?;
    let plugin = detail
        .scan
        .plugins
        .iter()
        .find(|plugin| plugin.id == plugin_id)
        .ok_or_else(|| AppError::Invalid(format!("{plugin_id} isn't an installed plugin")))?;
    let profile = detail.paths.profile(&detail.selection.profile);
    let installed = profile.installed_plugins();
    let text = read_text(&installed)?;
    let parsed = parse(&installed, &text)?;
    let after = without_install(
        &text,
        &parsed,
        plugin_id,
        detail.selection.project.as_deref(),
    )?;

    let mut notes = Vec::new();
    let folder = folder_removal(context, plugin, &parsed, profile.plugin_cache(), &mut notes);
    let switch = switch_removal(context, plugin, &mut notes)?;
    let mut record = PlannedFile::write(&installed, context.display(&installed), &text, &after);
    if !notes.is_empty() {
        record.diff = noted(record.diff, notes.join(" · "));
    }

    let mut files = vec![record];
    files.extend(switch);
    files.extend(folder);
    for file in &files {
        for path in file.change.written() {
            context.writer.check(path)?;
        }
    }
    Ok(Plan {
        summary: format!("Uninstall plugin {}", plugin.name),
        files,
        cost: cost_of(context, plugin_id),
    })
}

/// `text` without the install that applies to `project`: the plugin's whole member, or only its array element
/// while other projects keep installs of their own.
fn without_install(
    text: &str,
    parsed: &Value,
    plugin_id: &str,
    project: Option<&Path>,
) -> AppResult<String> {
    let installs = parsed
        .get("plugins")
        .and_then(|plugins| plugins.get(plugin_id))
        .ok_or_else(not_installed)?;
    let (index, _) = install_for(installs, project).ok_or_else(not_installed)?;
    let mut cut = vec![Key::Member("plugins"), Key::Member(plugin_id)];
    if let (Some(index), Some(list)) = (index, installs.as_array())
        && list.len() > 1
    {
        cut.push(Key::Index(index));
    }
    json_entry::remove(text, &cut)
}

/// `enabledPlugins[id]` cut from the settings file of the install's scope. Other settings files that name the
/// plugin keep it; the note says which.
fn switch_removal(
    context: &OpsContext,
    plugin: &PluginInfo,
    notes: &mut Vec<String>,
) -> AppResult<Option<PlannedFile>> {
    let detail = context.detail;
    let project = detail
        .selection
        .project
        .as_deref()
        .map(|root| detail.paths.project(root));
    let own = match (plugin.scope.as_deref(), &project) {
        (Some("project"), Some(project)) => project.settings(),
        (Some("local"), Some(project)) => project.settings_local(),
        _ => detail.paths.profile(&detail.selection.profile).settings(),
    };
    for switch in plugin.switches.iter().filter(|switch| switch.file != own) {
        notes.push(format!("{} still name it", switch.label));
    }
    if !plugin.switches.iter().any(|switch| switch.file == own) {
        return Ok(None);
    }
    let text = read_text(&own)?;
    let after = json_entry::remove(
        &text,
        &[Key::Member("enabledPlugins"), Key::Member(&plugin.id)],
    )?;
    Ok(Some(PlannedFile::write(
        &own,
        context.display(&own),
        &text,
        &after,
    )))
}

/// The plugin's folder to the Trash when it lies in the profile's plugin cache and no other install uses it, then
/// the cache folders it leaves empty; otherwise it stays, and the note says so.
fn folder_removal(
    context: &OpsContext,
    plugin: &PluginInfo,
    installed: &Value,
    cache: PathBuf,
    notes: &mut Vec<String>,
) -> Vec<PlannedFile> {
    let root = &plugin.root;
    let stays = || format!("The plugin's files stay in {}", context.display(root));
    if !root.starts_with(&cache) || root == &cache || shared(installed, root) {
        notes.push(stays());
        return Vec::new();
    }
    if !root.exists() {
        return Vec::new();
    }
    match folder_files(root, &PluginPaths::new(root).manifest(), false) {
        Ok(files) if !files.is_empty() => folder_trash(context, root, &files, &cache),
        Ok(_) => Vec::new(),
        Err(problem) => {
            notes.push(format!("{} ({problem})", stays()));
            Vec::new()
        }
    }
}

/// `root` holding `files` to the Trash, its manifest shown as removed, then the cache folders it leaves empty.
fn folder_trash(
    context: &OpsContext,
    root: &Path,
    files: &[(PathBuf, Vec<u8>)],
    cache: &Path,
) -> Vec<PlannedFile> {
    let manifest = PluginPaths::new(root).manifest();
    let shown = files
        .iter()
        .find(|(path, _)| *path == manifest)
        .and_then(|(_, bytes)| std::str::from_utf8(bytes).ok())
        .unwrap_or_default();
    let note = format!("Moves to the Trash · {} files", files.len());
    let trash = PlannedFile::trash(root, files, context.display(root), shown, note);
    let emptied = folders_left(None, root, cache, &[]);
    std::iter::once(trash)
        .chain(emptied.iter().map(|dir| PlannedFile::remove_dir(dir)))
        .collect()
}

/// More than one install in `installed_plugins.json` points at `root`.
fn shared(installed: &Value, root: &Path) -> bool {
    let Some(plugins) = installed.get("plugins").and_then(Value::as_object) else {
        return false;
    };
    plugins
        .values()
        .flat_map(|installs| match installs {
            Value::Array(list) => list.iter().collect(),
            single => vec![single],
        })
        .filter(|install| {
            install
                .get("installPath")
                .and_then(Value::as_str)
                .is_some_and(|path| Path::new(path) == root)
        })
        .count()
        > 1
}

/// Every listed item of the plugin goes to 0.
fn cost_of(context: &OpsContext, plugin_id: &str) -> Option<CostChange> {
    let detail = context.detail;
    let source = Source::Plugin {
        id: plugin_id.to_string(),
    };
    let items: Vec<_> = detail
        .scan
        .items
        .iter()
        .filter(|item| item.source == source)
        .filter_map(|item| {
            let listed = detail
                .environment
                .items
                .iter()
                .find(|listed| listed.id == item.id)?;
            Some((item, listed))
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    let cost = CostContext {
        project_root: detail.selection.project.clone(),
    };
    Some(removal_cost_of_all(&items, &cost))
}

fn read_text(file: &Path) -> AppResult<String> {
    fs::read_to_string(file).map_err(|e| AppError::Io(format!("{}: {e}", file.display())))
}

fn parse(file: &Path, text: &str) -> AppResult<Value> {
    serde_json::from_str(text)
        .map_err(|e| AppError::Invalid(format!("{} isn't valid JSON: {e}", file.display())))
}

fn not_installed() -> AppError {
    AppError::NotFound("The plugin is no longer in installed_plugins.json".into())
}
