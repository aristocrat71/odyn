//! Starts Claude Code with Odyn's hooks and status line command. The settings file and
//! its rules are in `odyn-core`.

use std::io;
use std::path::{Path, PathBuf};

use odyn_core::CommandBuilder;
use odyn_core::hooks::{Hooks, PROGRAM};
use odyn_core::launch;
use odyn_core::socket::{self, ADDRESS_ENV};
use odyn_core::statusline;
use tauri::{App, Manager};

/// What a new Claude Code gets from Odyn, apart from the ids of its session.
pub struct Launcher {
    /// Empty when the hook program is missing. The agents then show no status.
    hooks: Option<Hooks>,
    /// Where the hooks send their events: the address that this app listens on.
    socket: Option<PathBuf>,
}

/// Writes the settings file into the data folder. The hook program is `odyn-cli`,
/// next to the app's own program.
pub fn install(app: &App) -> Launcher {
    let hooks = app.path().app_data_dir().map_err(io::Error::other);
    let hooks = hooks.and_then(|folder| {
        let app = std::env::current_exe()?;
        let app = app.canonicalize().unwrap_or(app);
        let cli = app.parent().unwrap_or(Path::new("")).join(PROGRAM);
        // No session is known here, so a status line of one project gives no space or timer.
        let owner = statusline::owner(statusline::config_dir().as_deref(), None);
        Hooks::install(&folder, &cli, owner.as_ref())
    });
    if let Err(error) = &hooks {
        eprintln!("Odyn starts Claude Code without its hooks, so agents show no status: {error}");
    }
    Launcher {
        hooks: hooks.ok(),
        socket: socket::default_address(),
    }
}

impl Launcher {
    /// Claude Code in `folder`, with the hooks if they are still there.
    pub fn claude(&self, folder: &Path) -> io::Result<CommandBuilder> {
        self.linked(launch::claude(folder, self.settings())?)
    }

    /// Claude Code in `folder`, with `task` as its first prompt.
    pub fn with_task(&self, folder: &Path, task: &str) -> io::Result<CommandBuilder> {
        self.linked(launch::with_task(folder, task, self.settings())?)
    }

    /// Claude Code in `folder`, with the conversation `id` continued.
    pub fn resume(&self, folder: &Path, id: &str) -> io::Result<CommandBuilder> {
        self.linked(launch::resume(folder, id, self.settings())?)
    }

    fn settings(&self) -> Option<&Path> {
        self.hooks.as_ref().and_then(Hooks::settings_file)
    }

    fn linked(&self, mut command: CommandBuilder) -> io::Result<CommandBuilder> {
        if let Some(socket) = &self.socket {
            command.env(ADDRESS_ENV, socket);
        }
        Ok(command)
    }
}
