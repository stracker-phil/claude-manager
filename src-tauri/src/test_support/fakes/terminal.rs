//! A terminal launcher that only records what it was asked to start: in memory and, when given a file, as one
//! JSON line per request there.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::AppResult;
use crate::lock::MutexExt;
use crate::terminal::{LaunchRequest, TerminalLauncher};

/// The debug build's record of launches, in its data folder.
pub const LAUNCHES_FILE: &str = "launches.jsonl";

#[derive(Default)]
pub struct RecordingLauncher {
    file: Option<PathBuf>,
    requests: Mutex<Vec<LaunchRequest>>,
}

impl RecordingLauncher {
    /// Also appends each request to `file`.
    pub fn to_file(file: &Path) -> Self {
        Self {
            file: Some(file.to_path_buf()),
            requests: Mutex::default(),
        }
    }

    pub fn requests(&self) -> Vec<LaunchRequest> {
        self.requests.lock_unpoisoned().clone()
    }
}

impl TerminalLauncher for RecordingLauncher {
    fn launch(&self, request: &LaunchRequest) -> AppResult<String> {
        if let Some(file) = &self.file {
            let mut line = serde_json::to_string(request)?;
            line.push('\n');
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)?
                .write_all(line.as_bytes())?;
        }
        log::info!("Recorded a launch instead of opening a terminal");
        self.requests.lock_unpoisoned().push(request.clone());
        Ok(format!(
            "Recorded the launch in {}; the debug build opens no terminal",
            request.terminal.name()
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::terminal::TerminalApp;
    use crate::test_support::temp_config_dir;

    fn request(project: Option<&str>, config_dir: Option<&str>) -> LaunchRequest {
        LaunchRequest {
            project: project.map(PathBuf::from),
            config_dir: config_dir.map(PathBuf::from),
            terminal: TerminalApp::Terminal,
            resume: None,
        }
    }

    fn sample() -> [LaunchRequest; 3] {
        [
            request(Some("/w/projects/northwind-notes"), None),
            request(None, Some("/w/home/.claude-work")),
            request(Some("/w/projects/acme-api"), Some("/w/home/.claude-work")),
        ]
    }

    #[test]
    fn launches_are_recorded_in_order() {
        let launcher = RecordingLauncher::default();
        assert_eq!(launcher.requests(), vec![]);

        for request in sample() {
            launcher.launch(&request).unwrap();
        }

        assert_eq!(launcher.requests(), sample().to_vec());
    }

    #[test]
    fn each_launch_appends_one_json_line_to_the_file() {
        let dir = temp_config_dir();
        let file = dir.path().join(LAUNCHES_FILE);
        let launcher = RecordingLauncher::to_file(&file);

        for request in sample() {
            launcher.launch(&request).unwrap();
        }

        let text = fs::read_to_string(&file).unwrap();
        assert!(text.ends_with('\n'));
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(
            lines,
            vec![
                serde_json::json!({
                    "project": "/w/projects/northwind-notes",
                    "configDir": null,
                    "terminal": "terminal",
                    "resume": null
                }),
                serde_json::json!({
                    "project": null,
                    "configDir": "/w/home/.claude-work",
                    "terminal": "terminal",
                    "resume": null
                }),
                serde_json::json!({
                    "project": "/w/projects/acme-api",
                    "configDir": "/w/home/.claude-work",
                    "terminal": "terminal",
                    "resume": null
                }),
            ]
        );
        assert_eq!(launcher.requests(), sample().to_vec());
    }

    #[test]
    fn a_new_launcher_appends_to_the_file_an_earlier_one_wrote() {
        let dir = temp_config_dir();
        let file = dir.path().join(LAUNCHES_FILE);
        let [first, second, _] = sample();

        RecordingLauncher::to_file(&file).launch(&first).unwrap();
        RecordingLauncher::to_file(&file).launch(&second).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 2);
    }
}
