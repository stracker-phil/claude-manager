//! What a session of the environment runs with: the model, the context window and Claude Code's own share. The
//! session logs say it when they can (`sessions::Observed`); the settings decide the rest.

use chrono::{DateTime, Local};

use crate::cost::{Budget, CONTEXT_WINDOWS, compact, format_tokens};
use crate::sessions::Observed;
use crate::time_format;

/// How Claude Code marks a model that runs with the large window: `sonnet[1m]`.
const LARGE_WINDOW_SUFFIX: &str = "[1m]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFrom {
    LastSession,
    /// The past session the page shows.
    ThisSession,
    Setting,
    /// Neither: Claude Code picks.
    Default,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowFrom {
    /// The `model` setting asks for the large window.
    ModelSetting,
    /// A recent session on the model carried more than the small window holds.
    Sessions,
    /// The past session the page shows carried more than the small window holds.
    ThisSession,
    /// Settings → Claude Code, since nothing above says.
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    /// `claude-opus-5-5` from the latest session, else the `model` setting.
    pub model: Option<String>,
    pub model_from: ModelFrom,
    pub window: u32,
    pub window_from: WindowFrom,
    /// Claude Code's own share of every session: measured from the latest session, else Settings.
    pub core_tokens: u32,
    /// When the session the core was measured on started (RFC 3339); `None` while the core comes from Settings.
    pub core_measured: Option<String>,
}

impl Measure {
    pub fn new(model_setting: Option<&str>, observed: Option<&Observed>, budget: &Budget) -> Self {
        let (model, model_from) = match (observed, model_setting) {
            (Some(observed), _) => (Some(observed.model.clone()), ModelFrom::LastSession),
            (None, Some(setting)) => (Some(setting.to_string()), ModelFrom::Setting),
            (None, None) => (None, ModelFrom::Default),
        };
        let (window, window_from) =
            if model_setting.is_some_and(|m| m.ends_with(LARGE_WINDOW_SUFFIX)) {
                (largest_window(), WindowFrom::ModelSetting)
            } else {
                sessions_or_settings(
                    observed.is_some_and(|observed| observed.large_window),
                    budget,
                )
            };
        let measured = observed.filter(|observed| observed.core_tokens.is_some());
        Self {
            model,
            model_from,
            window,
            window_from,
            core_tokens: measured
                .and_then(|observed| observed.core_tokens)
                .unwrap_or(budget.core_tokens),
            core_measured: measured.map(|observed| observed.started.clone().unwrap_or_default()),
        }
    }

    /// What the past session that ran on `model` used: the large window when it or a recent session on its model
    /// (`large_window`) carried more than the small one; `core_tokens` as measured from its log.
    pub fn for_session(
        model: Option<&str>,
        peak_tokens: u32,
        large_window: bool,
        core_tokens: u32,
        budget: &Budget,
    ) -> Self {
        let (window, window_from) = if peak_tokens > CONTEXT_WINDOWS[0] {
            (largest_window(), WindowFrom::ThisSession)
        } else {
            sessions_or_settings(large_window, budget)
        };
        Self {
            model: model.map(str::to_string),
            model_from: if model.is_some() {
                ModelFrom::ThisSession
            } else {
                ModelFrom::Default
            },
            window,
            window_from,
            core_tokens,
            core_measured: None,
        }
    }

    /// `Model: claude-opus-5-5 · last session`, `Model setting: opus`, `Model: Claude Code’s default`.
    pub fn model_line(&self) -> String {
        match (self.model_from, &self.model) {
            (ModelFrom::LastSession, Some(model)) => format!("Model: {model} · last session"),
            (ModelFrom::ThisSession, Some(model)) => format!("Model: {model} · this session"),
            (ModelFrom::Setting, Some(model)) => format!("Model setting: {model}"),
            _ => "Model: Claude Code’s default".into(),
        }
    }

    pub fn window_note(&self) -> String {
        let (small, large) = (compact(CONTEXT_WINDOWS[0]), compact(largest_window()));
        match self.window_from {
            WindowFrom::ModelSetting => format!("The model setting asks for the {large} window."),
            WindowFrom::Sessions => format!(
                "A recent session on this model held more than {small} tokens, so it runs with the {large} window."
            ),
            WindowFrom::ThisSession => {
                format!("This session held more than {small} tokens, so it ran with the {large} window.")
            }
            WindowFrom::Settings => {
                "No recent session showed which window the model gets; Settings → Claude Code sets it.".into()
            }
        }
    }

    /// What the core category holds and where its size comes from.
    pub fn core_note(&self) -> String {
        match &self.core_measured {
            Some(started) => {
                let when = day(started)
                    .map(|day| format!(" on {day}"))
                    .unwrap_or_default();
                format!(
                    "Claude Code’s system prompt, tools and what it adds to every session: {} as your latest \
                     session{when} measured it",
                    format_tokens(self.core_tokens)
                )
            }
            None => {
                "Claude Code’s system prompt and built-in tools; its size is set in Settings".into()
            }
        }
    }
}

fn largest_window() -> u32 {
    CONTEXT_WINDOWS[CONTEXT_WINDOWS.len() - 1]
}

/// The large window when a recent session on the model needed it, else the window Settings sets.
fn sessions_or_settings(large_window: bool, budget: &Budget) -> (u32, WindowFrom) {
    if large_window {
        (largest_window(), WindowFrom::Sessions)
    } else {
        (budget.default_window, WindowFrom::Settings)
    }
}

/// `Oct 26` from an RFC 3339 timestamp.
fn day(timestamp: &str) -> Option<String> {
    DateTime::parse_from_rfc3339(timestamp)
        .ok()
        .map(|time| time_format::day(time.with_timezone(&Local)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPUS: &str = "claude-opus-5-5";

    fn observed() -> Observed {
        Observed {
            model: "claude-opus-5-5".into(),
            large_window: false,
            start_tokens: None,
            started: Some("2026-11-10T09:00:00Z".into()),
            core_tokens: None,
        }
    }

    fn budget(default_window: u32) -> Budget {
        Budget {
            default_window,
            ..Budget::from(16_000)
        }
    }

    #[test]
    fn the_model_comes_from_the_last_session_then_the_setting_then_claude_codes_default() {
        for (setting, observed, expected) in [
            (
                Some("sonnet"),
                Some(observed()),
                (Some("claude-opus-5-5"), ModelFrom::LastSession),
            ),
            (
                None,
                Some(observed()),
                (Some("claude-opus-5-5"), ModelFrom::LastSession),
            ),
            (Some("sonnet"), None, (Some("sonnet"), ModelFrom::Setting)),
            (None, None, (None, ModelFrom::Default)),
        ] {
            let measure = Measure::new(setting, observed.as_ref(), &budget(200_000));

            assert_eq!(
                (measure.model.as_deref(), measure.model_from),
                expected,
                "{setting:?}"
            );
        }
    }

    #[test]
    fn the_window_comes_from_the_model_setting_then_the_sessions_then_the_settings() {
        let large = Observed {
            large_window: true,
            ..observed()
        };
        for (setting, observed, default_window, expected) in [
            (
                Some("opus[1m]"),
                None,
                200_000,
                (1_000_000, WindowFrom::ModelSetting),
            ),
            (
                Some("opus[1m]"),
                Some(&large),
                200_000,
                (1_000_000, WindowFrom::ModelSetting),
            ),
            (
                Some("opus"),
                Some(&large),
                200_000,
                (1_000_000, WindowFrom::Sessions),
            ),
            (
                None,
                Some(&large),
                200_000,
                (1_000_000, WindowFrom::Sessions),
            ),
            (
                Some("opus"),
                Some(&observed()),
                200_000,
                (200_000, WindowFrom::Settings),
            ),
            (None, None, 200_000, (200_000, WindowFrom::Settings)),
            (None, None, 1_000_000, (1_000_000, WindowFrom::Settings)),
        ] {
            let measure = Measure::new(setting, observed, &budget(default_window));

            assert_eq!(
                (measure.window, measure.window_from),
                expected,
                "{setting:?} {default_window}"
            );
        }
    }

    #[test]
    fn the_core_is_the_measured_one_when_a_session_measured_it_else_the_settings() {
        let measured = Observed {
            core_tokens: Some(14_000),
            ..observed()
        };

        let from_session = Measure::new(None, Some(&measured), &budget(200_000));
        let from_settings = Measure::new(None, Some(&observed()), &budget(200_000));
        let without_sessions = Measure::new(None, None, &budget(200_000));

        assert_eq!(from_session.core_tokens, 14_000);
        assert_eq!(
            from_session.core_measured.as_deref(),
            Some("2026-11-10T09:00:00Z")
        );
        assert_eq!(from_settings.core_tokens, 16_000);
        assert_eq!(from_settings.core_measured, None);
        assert_eq!(without_sessions.core_tokens, 16_000);
        assert_eq!(without_sessions.core_measured, None);
    }

    #[test]
    fn the_model_line_names_where_the_model_comes_from() {
        for (setting, observed, expected) in [
            (
                Some("sonnet"),
                Some(observed()),
                "Model: claude-opus-5-5 · last session",
            ),
            (Some("sonnet[1m]"), None, "Model setting: sonnet[1m]"),
            (None, None, "Model: Claude Code’s default"),
        ] {
            let measure = Measure::new(setting, observed.as_ref(), &budget(200_000));

            assert_eq!(measure.model_line(), expected, "{setting:?}");
        }
    }

    #[test]
    fn the_window_note_says_which_source_decided() {
        let large = Observed {
            large_window: true,
            ..observed()
        };
        for (setting, observed, expected) in [
            (
                Some("opus[1m]"),
                None,
                "The model setting asks for the 1M window.",
            ),
            (
                None,
                Some(&large),
                "A recent session on this model held more than 200k tokens, so it runs with the 1M window.",
            ),
            (
                None,
                None,
                "No recent session showed which window the model gets; Settings → Claude Code sets it.",
            ),
        ] {
            let measure = Measure::new(setting, observed, &budget(200_000));

            assert_eq!(measure.window_note(), expected, "{setting:?}");
        }
    }

    #[test]
    fn the_core_note_names_the_measured_size_and_day_or_points_to_settings() {
        let measured = |started: Option<&str>| Observed {
            core_tokens: Some(14_000),
            started: started.map(String::from),
            ..observed()
        };
        let note = |observed: Option<&Observed>| {
            Measure::new(None, observed, &budget(200_000)).core_note()
        };

        assert_eq!(
            note(Some(&measured(Some("2026-11-10T12:00:00Z")))),
            "Claude Code’s system prompt, tools and what it adds to every session: ≈ 14k as your latest session on \
             Nov 10 measured it"
        );
        for started in [None, Some(""), Some("last Tuesday")] {
            assert_eq!(
                note(Some(&measured(started))),
                "Claude Code’s system prompt, tools and what it adds to every session: ≈ 14k as your latest session \
                 measured it",
                "{started:?}"
            );
        }
        assert_eq!(
            note(None),
            "Claude Code’s system prompt and built-in tools; its size is set in Settings"
        );
    }

    #[test]
    fn a_past_session_ran_with_the_large_window_when_it_or_a_recent_session_on_its_model_needed_it()
    {
        for (peak, large_window, default_window, expected) in [
            (
                236_000,
                false,
                200_000,
                (1_000_000, WindowFrom::ThisSession),
            ),
            (236_000, true, 200_000, (1_000_000, WindowFrom::ThisSession)),
            (30_000, true, 200_000, (1_000_000, WindowFrom::Sessions)),
            (200_000, false, 200_000, (200_000, WindowFrom::Settings)),
            (30_000, false, 200_000, (200_000, WindowFrom::Settings)),
            (30_000, false, 1_000_000, (1_000_000, WindowFrom::Settings)),
        ] {
            let measure = Measure::for_session(
                Some(OPUS),
                peak,
                large_window,
                14_000,
                &budget(default_window),
            );

            assert_eq!(
                (measure.window, measure.window_from),
                expected,
                "{peak} {large_window} {default_window}"
            );
        }
    }

    #[test]
    fn a_past_sessions_model_core_and_texts_are_its_own() {
        let measure = Measure::for_session(Some(OPUS), 236_000, false, 14_000, &budget(200_000));

        assert_eq!(measure.model.as_deref(), Some(OPUS));
        assert_eq!(measure.model_from, ModelFrom::ThisSession);
        assert_eq!(measure.core_tokens, 14_000);
        assert_eq!(measure.core_measured, None);
        assert_eq!(
            measure.model_line(),
            "Model: claude-opus-5-5 · this session"
        );
        assert_eq!(
            measure.window_note(),
            "This session held more than 200k tokens, so it ran with the 1M window."
        );
    }

    #[test]
    fn a_past_session_without_a_model_reads_as_claude_codes_default() {
        let measure = Measure::for_session(None, 30_000, false, 16_000, &budget(200_000));

        assert_eq!(measure.model, None);
        assert_eq!(measure.model_from, ModelFrom::Default);
        assert_eq!(measure.model_line(), "Model: Claude Code’s default");
    }
}
