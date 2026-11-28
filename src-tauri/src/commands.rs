//! Tauri commands of the app core; feature modules keep theirs in their own `commands.rs`.

use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};
use crate::launch::LaunchEvent;
use crate::state::AppState;

/// Runs `work` with the app's state on a blocking thread: a command that saves (and syncs) a file or walks folders
/// never holds the main thread or an async worker.
pub async fn blocking<R: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle, &AppState) -> AppResult<R> + Send + 'static,
) -> AppResult<R> {
    tauri::async_runtime::spawn_blocking(move || work(&app, &app.state::<AppState>()))
        .await
        .map_err(|e| AppError::Internal(format!("The command failed: {e}")))?
}

/// Opens an https link in the default browser; the webview itself never navigates away (ADR 0018).
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> AppResult<()> {
    if !is_web_url(&url) {
        return Err(AppError::Invalid(format!("Not a web link: {url}")));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::Io(e.to_string()))
}

/// Only https links with a host leave the app, and without credentials, which the browser would send on.
pub fn is_web_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

/// The page listens: it takes what waited for it.
#[tauri::command]
pub fn take_launch_events(state: State<'_, AppState>) -> Vec<LaunchEvent> {
    state.launches.take_events()
}

#[tauri::command]
pub fn log_frontend_error(message: String) {
    log::error!(target: "frontend", "{}", sanitize_log_text(&message));
}

const MAX_LOGGED_BYTES: usize = 4096;

/// Bounds page-supplied text and escapes line breaks, so it cannot flood the log or forge log lines.
pub fn sanitize_log_text(text: &str) -> String {
    text[..text.floor_char_boundary(MAX_LOGGED_BYTES)]
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_in_logged_text_are_escaped() {
        assert_eq!(
            sanitize_log_text("one\ntwo\r\nthree"),
            "one\\ntwo\\r\\nthree"
        );
    }

    #[test]
    fn short_text_is_logged_unchanged() {
        assert_eq!(sanitize_log_text("plain ü text"), "plain ü text");
        assert_eq!(sanitize_log_text(""), "");
    }

    #[test]
    fn logged_text_is_capped_at_the_byte_limit() {
        let text = "a".repeat(MAX_LOGGED_BYTES + 100);
        assert_eq!(sanitize_log_text(&text), "a".repeat(MAX_LOGGED_BYTES));
    }

    #[test]
    fn logged_text_is_cut_on_a_char_boundary() {
        let text = format!("{}{}", "a".repeat(MAX_LOGGED_BYTES - 1), "ü".repeat(10));
        assert_eq!(sanitize_log_text(&text), "a".repeat(MAX_LOGGED_BYTES - 1));
    }

    #[test]
    fn only_https_links_with_a_host_are_web_urls() {
        for url in [
            "https://example.com",
            "https://example.com/path?q=1#frag",
            "https://sub.example.com:8443/",
        ] {
            assert!(is_web_url(url), "{url}");
        }
    }

    #[test]
    fn other_links_are_not_web_urls() {
        for url in [
            "http://example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "claude-manager://open",
            "mailto:a@example.com",
            "example.com",
            "/relative/path",
            "",
            "https://",
            "https://admin:hunter2@example.com/",
            "https://admin@example.com/",
            "https://:hunter2@example.com/",
        ] {
            assert!(!is_web_url(url), "{url}");
        }
    }
}
