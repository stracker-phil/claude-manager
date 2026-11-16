//! Building a command: `Command::new(id, title)`, its flags, then its work.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::Host;
use crate::error::AppResult;

pub type RunFuture = Pin<Box<dyn Future<Output = AppResult<()>> + Send>>;
pub(super) type Run<H> = Arc<dyn Fn(H, String) -> RunFuture + Send + Sync>;
type Check<H> = Arc<dyn Fn(&H) -> bool + Send + Sync>;

/// What help, menus and the palette know about a command.
pub struct Info<H> {
    pub title: &'static str,
    /// One line for help and the palette.
    pub help: &'static str,
    /// Left out of help and the command list (e.g. closing whichever window has focus).
    pub hidden: bool,
    pub(super) enabled: Option<Check<H>>,
}

/// A command before it gets its `run`.
pub struct Spec<H> {
    pub(super) id: &'static str,
    pub(super) info: Info<H>,
}

impl<H: Host> Spec<H> {
    pub fn help(mut self, help: &'static str) -> Self {
        self.info.help = help;
        self
    }

    pub fn hidden(mut self) -> Self {
        self.info.hidden = true;
        self
    }

    /// A disabled command doesn't run, is grayed in menus and left out of the palette.
    pub fn enabled_when(mut self, check: impl Fn(&H) -> bool + Send + Sync + 'static) -> Self {
        self.info.enabled = Some(Arc::new(check));
        self
    }

    pub fn run<F, Fut>(self, run: F) -> Command<H>
    where
        F: Fn(H) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = AppResult<()>> + Send + 'static,
    {
        Command {
            id: self.id,
            info: self.info,
            run: Arc::new(move |host, _| Box::pin(run(host))),
        }
    }

    /// For work that returns at once.
    pub fn run_now(self, run: impl Fn(&H) + Send + Sync + 'static) -> Command<H> {
        let run = Arc::new(run);
        self.run(move |host| {
            let run = Arc::clone(&run);
            async move {
                run(&host);
                Ok(())
            }
        })
    }

    /// A family: the id is the prefix, `prefix` + argument runs it.
    pub fn family(self, arg: &'static str) -> FamilySpec<H> {
        FamilySpec {
            prefix: self.id,
            arg,
            info: self.info,
        }
    }
}

pub struct Command<H> {
    pub(super) id: &'static str,
    pub(super) info: Info<H>,
    pub(super) run: Run<H>,
}

impl<H: Host> Command<H> {
    /// A command is built in two steps: its spec, then `run` adds the work.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(id: &'static str, title: &'static str) -> Spec<H> {
        Spec {
            id,
            info: Info {
                title,
                help: title,
                hidden: false,
                enabled: None,
            },
        }
    }
}

pub struct FamilySpec<H> {
    prefix: &'static str,
    arg: &'static str,
    info: Info<H>,
}

impl<H: Host> FamilySpec<H> {
    pub fn run<F, Fut>(self, run: F) -> Family<H>
    where
        F: Fn(H, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = AppResult<()>> + Send + 'static,
    {
        Family {
            prefix: self.prefix,
            arg: self.arg,
            info: self.info,
            run: Arc::new(move |host, argument| Box::pin(run(host, argument))),
        }
    }
}

pub struct Family<H> {
    pub(super) prefix: &'static str,
    /// The argument as help shows it, e.g. `<page>`.
    pub arg: &'static str,
    pub(super) info: Info<H>,
    pub(super) run: Run<H>,
}
