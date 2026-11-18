//! Every action is a command with an id (ADR 0008). Menus, the page's shortcuts, the palette, the CLI and links
//! run commands by id, so callers never import the features; each feature registers its commands here.
//!
//! The bus is generic over its host (the app, or a test double), which reports failures.

pub mod app;
mod command;
mod commands;

pub use app::{Commands, spawn};
pub use command::{Command, Family, Info, RunFuture};
pub use commands::register;

use crate::error::{AppError, AppResult};

use self::command::Run;

/// What the bus needs from the app around it.
pub trait Host: Clone + Send + Sync + 'static {
    fn report_failure(&self, id: &str, error: &AppError);
}

enum Entry<H> {
    Command(Command<H>),
    Family(Family<H>),
}

struct Found<'a, H> {
    info: &'a Info<H>,
    run: &'a Run<H>,
    /// Where the argument starts in the id.
    argument: usize,
}

pub struct CommandBus<H> {
    entries: Vec<Entry<H>>,
}

impl<H> Default for CommandBus<H> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<H: Host> CommandBus<H> {
    /// A later registration of the same id replaces the earlier one.
    pub fn add(&mut self, command: Command<H>) {
        self.entries
            .retain(|entry| !matches!(entry, Entry::Command(c) if c.id == command.id));
        self.entries.push(Entry::Command(command));
    }

    pub fn add_family(&mut self, family: Family<H>) {
        self.entries
            .retain(|entry| !matches!(entry, Entry::Family(f) if f.prefix == family.prefix));
        self.entries.push(Entry::Family(family));
    }

    /// An exact id first, else the family with the longest matching prefix.
    fn find(&self, id: &str) -> Option<Found<'_, H>> {
        let exact = self.entries.iter().find_map(|entry| match entry {
            Entry::Command(c) if c.id == id => Some(Found {
                info: &c.info,
                run: &c.run,
                argument: id.len(),
            }),
            _ => None,
        });
        exact.or_else(|| {
            self.entries
                .iter()
                .filter_map(|entry| match entry {
                    Entry::Family(f) if id.starts_with(f.prefix) => Some(f),
                    _ => None,
                })
                .max_by_key(|f| f.prefix.len())
                .map(|f| Found {
                    info: &f.info,
                    run: &f.run,
                    argument: f.prefix.len(),
                })
        })
    }

    pub fn available<'a>(&'a self, host: &'a H) -> Available<'a, H> {
        Available { bus: self, host }
    }

    pub fn knows(&self, id: &str) -> bool {
        self.find(id).is_some()
    }

    pub fn info(&self, id: &str) -> Option<&Info<H>> {
        self.find(id).map(|found| found.info)
    }

    /// Known and not switched off by its enabled check.
    pub fn is_enabled(&self, host: &H, id: &str) -> bool {
        self.find(id).is_some_and(|found| enabled(found.info, host))
    }

    /// The commands a list shows, in registration order: a command's id, a family's prefix with its argument
    /// (`app:settings:<page>`); hidden ones are left out.
    pub fn visible(&self) -> Vec<(String, &Info<H>)> {
        self.entries
            .iter()
            .map(|entry| match entry {
                Entry::Command(c) => (c.id.to_string(), &c.info),
                Entry::Family(f) => (format!("{}{}", f.prefix, f.arg), &f.info),
            })
            .filter(|(_, info)| !info.hidden)
            .collect()
    }

    pub fn family(&self, prefix: &str) -> Option<&Family<H>> {
        self.entries.iter().find_map(|entry| match entry {
            Entry::Family(f) if f.prefix == prefix => Some(f),
            _ => None,
        })
    }

    /// The command's work, ready to await; refused when it is unknown or disabled.
    pub fn start(&self, host: H, id: &str) -> AppResult<RunFuture> {
        let found = self
            .find(id)
            .ok_or_else(|| AppError::NotFound(format!("Unknown command “{id}”.")))?;
        if !enabled(found.info, &host) {
            return Err(AppError::Invalid(format!(
                "“{id}” isn't available right now."
            )));
        }
        Ok((found.run)(host, id[found.argument..].to_string()))
    }

    /// Runs the command and returns its failure.
    pub async fn run_or_err(&self, host: H, id: &str) -> AppResult<()> {
        self.start(host, id)?.await
    }

    /// Logs an unknown id; the host reports a failure.
    pub async fn run(&self, host: H, id: &str) {
        if !self.knows(id) {
            log::warn!("Unknown command: {id}");
            return;
        }
        if let Err(e) = self.run_or_err(host.clone(), id).await {
            host.report_failure(id, &e);
        }
    }
}

/// Which commands exist and can run now; menus leave out unknown ones and gray disabled ones.
pub trait CommandStatus {
    fn knows(&self, id: &str) -> bool;
    fn is_enabled(&self, id: &str) -> bool;
}

/// The bus seen from one host.
pub struct Available<'a, H> {
    bus: &'a CommandBus<H>,
    host: &'a H,
}

impl<H: Host> CommandStatus for Available<'_, H> {
    fn knows(&self, id: &str) -> bool {
        self.bus.knows(id)
    }

    fn is_enabled(&self, id: &str) -> bool {
        self.bus.is_enabled(self.host, id)
    }
}

fn enabled<H>(info: &Info<H>, host: &H) -> bool {
    info.enabled.as_ref().is_none_or(|check| check(host))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct TestHost {
        enabled: Arc<AtomicBool>,
        failures: Arc<Mutex<Vec<(String, AppError)>>>,
        ran: Arc<Mutex<Vec<String>>>,
    }

    impl Default for TestHost {
        fn default() -> Self {
            Self {
                enabled: Arc::new(AtomicBool::new(true)),
                failures: Arc::default(),
                ran: Arc::default(),
            }
        }
    }

    impl TestHost {
        fn ran(&self) -> Vec<String> {
            self.ran.lock().unwrap().clone()
        }

        fn failures(&self) -> Vec<(String, AppError)> {
            self.failures.lock().unwrap().clone()
        }
    }

    impl Host for TestHost {
        fn report_failure(&self, id: &str, error: &AppError) {
            self.failures
                .lock()
                .unwrap()
                .push((id.to_string(), error.clone()));
        }
    }

    fn logging(id: &'static str) -> Command<TestHost> {
        Command::new(id, "Title").run_now(move |host: &TestHost| {
            host.ran.lock().unwrap().push(id.to_string());
        })
    }

    fn logging_family(prefix: &'static str) -> Family<TestHost> {
        Command::new(prefix, "Title").family("<arg>").run(
            move |host: TestHost, argument| async move {
                host.ran.lock().unwrap().push(format!("{prefix}{argument}"));
                Ok(())
            },
        )
    }

    fn failing(id: &'static str) -> Command<TestHost> {
        Command::new(id, "Title").run(|_| async { Err(AppError::Io("boom".into())) })
    }

    fn toggleable(id: &'static str) -> Command<TestHost> {
        Command::new(id, "Toggle")
            .enabled_when(|host: &TestHost| host.enabled.load(Ordering::SeqCst))
            .run_now(move |host| host.ran.lock().unwrap().push(id.to_string()))
    }

    #[tokio::test]
    async fn an_unknown_id_is_not_found() {
        let bus = CommandBus::<TestHost>::default();
        let error = bus
            .run_or_err(TestHost::default(), "nope:nothing")
            .await
            .unwrap_err();
        assert!(matches!(error, AppError::NotFound(_)), "{error:?}");
        assert!(!bus.knows("nope:nothing"));
        assert!(bus.info("nope:nothing").is_none());
    }

    #[tokio::test]
    async fn a_registered_command_runs() {
        let mut bus = CommandBus::default();
        bus.add(logging("app:open"));
        let host = TestHost::default();

        assert_eq!(bus.run_or_err(host.clone(), "app:open").await, Ok(()));

        assert!(bus.knows("app:open"));
        assert_eq!(host.ran(), ["app:open"]);
    }

    #[tokio::test]
    async fn a_failing_command_returns_its_error() {
        let mut bus = CommandBus::default();
        bus.add(failing("app:open"));
        assert_eq!(
            bus.run_or_err(TestHost::default(), "app:open").await,
            Err(AppError::Io("boom".into()))
        );
    }

    #[tokio::test]
    async fn run_hands_a_failure_to_the_host() {
        let mut bus = CommandBus::default();
        bus.add(failing("app:open"));
        let host = TestHost::default();

        bus.run(host.clone(), "app:open").await;

        assert_eq!(
            host.failures(),
            [("app:open".to_string(), AppError::Io("boom".into()))]
        );
    }

    #[tokio::test]
    async fn run_does_not_report_an_unknown_id() {
        let bus = CommandBus::<TestHost>::default();
        let host = TestHost::default();
        bus.run(host.clone(), "nope:nothing").await;
        assert!(host.failures().is_empty());
    }

    #[tokio::test]
    async fn run_does_not_report_a_success() {
        let mut bus = CommandBus::default();
        bus.add(logging("app:open"));
        let host = TestHost::default();
        bus.run(host.clone(), "app:open").await;
        assert_eq!(host.ran(), ["app:open"]);
        assert!(host.failures().is_empty());
    }

    #[tokio::test]
    async fn a_family_runs_with_the_argument_after_its_prefix() {
        let mut bus = CommandBus::default();
        bus.add_family(logging_family("filter:set:"));
        let host = TestHost::default();

        bus.run_or_err(host.clone(), "filter:set:Mine")
            .await
            .unwrap();

        assert!(bus.knows("filter:set:Mine"));
        assert_eq!(host.ran(), ["filter:set:Mine"]);
    }

    #[tokio::test]
    async fn the_longest_matching_family_prefix_wins() {
        let mut bus = CommandBus::default();
        bus.add_family(Command::new("settings:", "Settings").family("<page>").run(
            |host: TestHost, argument| async move {
                host.ran.lock().unwrap().push(format!("page={argument}"));
                Ok(())
            },
        ));
        bus.add_family(
            Command::new("settings:open:", "Settings")
                .family("<page>")
                .run(|host: TestHost, argument| async move {
                    host.ran.lock().unwrap().push(format!("open={argument}"));
                    Ok(())
                }),
        );
        let host = TestHost::default();

        bus.run_or_err(host.clone(), "settings:open:general")
            .await
            .unwrap();
        bus.run_or_err(host.clone(), "settings:general")
            .await
            .unwrap();

        assert_eq!(host.ran(), ["open=general", "page=general"]);
    }

    #[tokio::test]
    async fn an_exact_command_beats_a_family() {
        let mut bus = CommandBus::default();
        bus.add_family(logging_family("settings:"));
        bus.add(logging("settings:open"));
        let host = TestHost::default();

        bus.run_or_err(host.clone(), "settings:open").await.unwrap();

        assert_eq!(host.ran(), ["settings:open"]);
    }

    #[test]
    fn a_family_is_found_by_its_prefix_with_its_argument_hint() {
        let mut bus = CommandBus::<TestHost>::default();
        bus.add_family(logging_family("filter:set:"));

        assert_eq!(bus.family("filter:set:").unwrap().arg, "<arg>");
        assert!(bus.family("missing:").is_none());
    }

    #[tokio::test]
    async fn a_disabled_command_is_refused_and_does_not_run() {
        let mut bus = CommandBus::default();
        bus.add(toggleable("status:toggle"));
        let host = TestHost::default();
        host.enabled.store(false, Ordering::SeqCst);

        assert!(bus.knows("status:toggle"));
        assert!(!bus.is_enabled(&host, "status:toggle"));
        let error = bus
            .run_or_err(host.clone(), "status:toggle")
            .await
            .unwrap_err();
        assert!(matches!(error, AppError::Invalid(_)), "{error:?}");
        assert!(host.ran().is_empty());

        host.enabled.store(true, Ordering::SeqCst);
        assert!(bus.is_enabled(&host, "status:toggle"));
        bus.run_or_err(host.clone(), "status:toggle").await.unwrap();
        assert_eq!(host.ran(), ["status:toggle"]);
    }

    #[tokio::test]
    async fn a_disabled_family_is_refused_and_does_not_run() {
        let mut bus = CommandBus::default();
        bus.add_family(
            Command::new("page:", "Window Action")
                .enabled_when(|host: &TestHost| host.enabled.load(Ordering::SeqCst))
                .family("<command>")
                .run(|host: TestHost, argument| async move {
                    host.ran.lock().unwrap().push(argument);
                    Ok(())
                }),
        );
        let host = TestHost::default();
        host.enabled.store(false, Ordering::SeqCst);

        let error = bus
            .run_or_err(host.clone(), "page:view.toggleSidebar")
            .await
            .unwrap_err();

        assert!(matches!(error, AppError::Invalid(_)), "{error:?}");
        assert!(host.ran().is_empty());
    }

    #[tokio::test]
    async fn run_reports_a_refused_disabled_command_to_the_host() {
        let mut bus = CommandBus::default();
        bus.add(toggleable("status:toggle"));
        let host = TestHost::default();
        host.enabled.store(false, Ordering::SeqCst);

        bus.run(host.clone(), "status:toggle").await;

        let failures = host.failures();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].0, "status:toggle");
        assert!(matches!(failures[0].1, AppError::Invalid(_)));
        assert!(host.ran().is_empty());
    }

    #[test]
    fn an_unknown_command_is_not_enabled() {
        let bus = CommandBus::<TestHost>::default();
        assert!(!bus.is_enabled(&TestHost::default(), "nope:nothing"));
    }

    #[tokio::test]
    async fn registering_an_id_again_replaces_the_command() {
        let mut bus = CommandBus::default();
        bus.add(failing("app:open"));
        bus.add(logging("app:open"));
        let host = TestHost::default();

        bus.run_or_err(host.clone(), "app:open").await.unwrap();

        assert_eq!(host.ran(), ["app:open"]);
    }

    #[tokio::test]
    async fn registering_a_family_prefix_again_replaces_the_family() {
        let mut bus = CommandBus::default();
        bus.add_family(
            Command::new("page:", "Old")
                .family("<a>")
                .run(|_: TestHost, _| async { Err(AppError::Io("old".into())) }),
        );
        bus.add_family(logging_family("page:"));
        let host = TestHost::default();

        bus.run_or_err(host.clone(), "page:x").await.unwrap();

        assert_eq!(host.ran(), ["page:x"]);
        assert_eq!(bus.family("page:").unwrap().arg, "<arg>");
    }

    #[test]
    fn info_carries_the_title_help_and_hidden_flag() {
        let mut bus = CommandBus::<TestHost>::default();
        bus.add(
            Command::new("app:open", "Open Window")
                .help("Opens the window.")
                .hidden()
                .run_now(|_| {}),
        );
        bus.add(logging("plain"));

        let info = bus.info("app:open").unwrap();
        assert_eq!(info.title, "Open Window");
        assert_eq!(info.help, "Opens the window.");
        assert!(info.hidden);
        let defaults = bus.info("plain").unwrap();
        assert_eq!(defaults.help, "Title");
        assert!(!defaults.hidden);
    }

    #[test]
    fn visible_lists_commands_and_families_in_registration_order_without_the_hidden_ones() {
        let mut bus = CommandBus::<TestHost>::default();
        bus.add(logging("app:open"));
        bus.add(
            Command::new("app:secret", "Secret")
                .hidden()
                .run_now(|_| {}),
        );
        bus.add_family(logging_family("filter:set:"));
        bus.add_family(
            Command::new("page:", "Window Action")
                .hidden()
                .family("<command>")
                .run(|_: TestHost, _| async { Ok(()) }),
        );
        bus.add(logging("app:close"));

        let visible = bus.visible();

        assert_eq!(
            visible
                .iter()
                .map(|(id, info)| (id.as_str(), info.title))
                .collect::<Vec<_>>(),
            [
                ("app:open", "Title"),
                ("filter:set:<arg>", "Title"),
                ("app:close", "Title"),
            ]
        );
    }

    #[test]
    fn visible_lists_a_replaced_registration_once_at_its_new_place() {
        let mut bus = CommandBus::<TestHost>::default();
        bus.add(logging("app:open"));
        bus.add(logging("app:close"));
        bus.add(logging("app:open"));

        let ids: Vec<String> = bus.visible().into_iter().map(|(id, _)| id).collect();

        assert_eq!(ids, ["app:close", "app:open"]);
    }

    #[test]
    fn an_empty_bus_has_nothing_visible() {
        assert!(CommandBus::<TestHost>::default().visible().is_empty());
    }

    #[test]
    fn available_reports_what_exists_and_what_is_enabled_for_the_host() {
        let mut bus = CommandBus::default();
        bus.add(logging("app:open"));
        bus.add(toggleable("status:toggle"));
        let host = TestHost::default();
        host.enabled.store(false, Ordering::SeqCst);

        let status = bus.available(&host);

        assert!(status.knows("app:open"));
        assert!(status.is_enabled("app:open"));
        assert!(status.knows("status:toggle"));
        assert!(!status.is_enabled("status:toggle"));
        assert!(!status.knows("nope:nothing"));
        assert!(!status.is_enabled("nope:nothing"));
    }
}
