//! The terminal apps a session can open in, and which of them are installed.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The terminal app Launch Claude Code opens (Settings → Claude Code).
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "lowercase")]
pub enum TerminalApp {
    #[default]
    Terminal,
    Iterm,
    Ghostty,
    Warp,
}

impl TerminalApp {
    pub const ALL: [TerminalApp; 4] = [Self::Terminal, Self::Iterm, Self::Ghostty, Self::Warp];

    /// The app's name, as `open -a` takes it and Settings shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Terminal => "Terminal",
            Self::Iterm => "iTerm",
            Self::Ghostty => "Ghostty",
            Self::Warp => "Warp",
        }
    }

    fn bundle(self) -> &'static str {
        match self {
            Self::Terminal => "Terminal.app",
            Self::Iterm => "iTerm.app",
            Self::Ghostty => "Ghostty.app",
            Self::Warp => "Warp.app",
        }
    }
}

/// A terminal app as Settings offers it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfo {
    pub app: TerminalApp,
    pub name: String,
    /// Its bundle is in one of the applications folders.
    pub installed: bool,
}

/// Where macOS keeps apps: Terminal in `/System/Applications/Utilities`, the others in `/Applications` or
/// `~/Applications`.
pub fn application_dirs(home: &Path) -> Vec<PathBuf> {
    vec![
        PathBuf::from("/Applications"),
        home.join("Applications"),
        PathBuf::from("/System/Applications/Utilities"),
        PathBuf::from("/Applications/Utilities"),
    ]
}

/// Every terminal app, in Settings' order, installed when its bundle is in one of `dirs`.
pub fn terminals(dirs: &[PathBuf]) -> Vec<TerminalInfo> {
    TerminalApp::ALL
        .iter()
        .map(|&app| TerminalInfo {
            app,
            name: app.name().into(),
            installed: dirs.iter().any(|dir| dir.join(app.bundle()).is_dir()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::temp_config_dir;

    fn installed(infos: &[TerminalInfo]) -> Vec<(&str, bool)> {
        infos
            .iter()
            .map(|info| (info.name.as_str(), info.installed))
            .collect()
    }

    #[test]
    fn every_terminal_is_listed_in_settings_order_and_none_is_installed_in_empty_folders() {
        let empty = temp_config_dir();

        assert_eq!(
            installed(&terminals(&[empty.path().to_path_buf()])),
            [
                ("Terminal", false),
                ("iTerm", false),
                ("Ghostty", false),
                ("Warp", false)
            ]
        );
        assert_eq!(
            installed(&terminals(&[])),
            [
                ("Terminal", false),
                ("iTerm", false),
                ("Ghostty", false),
                ("Warp", false)
            ]
        );
    }

    #[test]
    fn a_terminal_is_installed_when_its_bundle_is_in_any_of_the_folders() {
        let system = temp_config_dir();
        let user = temp_config_dir();
        fs::create_dir(system.path().join("Terminal.app")).unwrap();
        fs::create_dir(user.path().join("Ghostty.app")).unwrap();
        fs::create_dir(user.path().join("iTerm.app")).unwrap();

        let infos = terminals(&[system.path().to_path_buf(), user.path().to_path_buf()]);

        assert_eq!(
            installed(&infos),
            [
                ("Terminal", true),
                ("iTerm", true),
                ("Ghostty", true),
                ("Warp", false)
            ]
        );
        assert_eq!(
            infos.iter().map(|info| info.app).collect::<Vec<_>>(),
            [
                TerminalApp::Terminal,
                TerminalApp::Iterm,
                TerminalApp::Ghostty,
                TerminalApp::Warp
            ]
        );
    }

    #[test]
    fn a_file_named_like_a_bundle_does_not_count_as_installed() {
        let dir = temp_config_dir();
        fs::write(dir.path().join("Warp.app"), "").unwrap();

        assert_eq!(
            installed(&terminals(&[dir.path().to_path_buf()]))[3],
            ("Warp", false)
        );
    }

    #[test]
    fn the_application_folders_are_the_system_ones_and_the_homes() {
        assert_eq!(
            application_dirs(Path::new("/w/home")),
            [
                PathBuf::from("/Applications"),
                PathBuf::from("/w/home/Applications"),
                PathBuf::from("/System/Applications/Utilities"),
                PathBuf::from("/Applications/Utilities"),
            ]
        );
    }

    #[test]
    fn terminal_apps_serialize_as_lowercase_names_and_read_back() {
        for (app, name) in [
            (TerminalApp::Terminal, "terminal"),
            (TerminalApp::Iterm, "iterm"),
            (TerminalApp::Ghostty, "ghostty"),
            (TerminalApp::Warp, "warp"),
        ] {
            assert_eq!(serde_json::to_value(app).unwrap(), serde_json::json!(name));
            assert_eq!(
                serde_json::from_value::<TerminalApp>(serde_json::json!(name)).unwrap(),
                app,
                "{name}"
            );
        }
        assert_eq!(TerminalApp::default(), TerminalApp::Terminal);
    }

    #[test]
    fn a_terminal_info_serializes_with_camel_case_fields() {
        let info = TerminalInfo {
            app: TerminalApp::Iterm,
            name: "iTerm".into(),
            installed: true,
        };

        assert_eq!(
            serde_json::to_value(&info).unwrap(),
            serde_json::json!({ "app": "iterm", "name": "iTerm", "installed": true })
        );
    }
}
