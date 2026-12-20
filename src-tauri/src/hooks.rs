//! Starts Claude Code with Odyn's hooks and status line command. The settings file and
//! its rules are in `odyn-core`.

use std::io;
use std::path::{Path, PathBuf};

use odyn_core::choice::Choice;
use odyn_core::hooks::{Hooks, PROGRAM};
use odyn_core::launch;
use odyn_core::master::{self, Master};
use odyn_core::models::Models;
use odyn_core::socket::{self, ADDRESS_ENV};
use odyn_core::statusline;
use odyn_core::{CommandBuilder, Registry};
use tauri::{App, Manager};

/// What a new Claude Code gets from Odyn, apart from the ids of its session.
pub struct Launcher {
    /// Empty when the hook program is missing. The agents then show no status.
    hooks: Option<Hooks>,
    /// Where the hooks send their events: the address that this app listens on.
    socket: Option<PathBuf>,
    /// Empty when the program that the master runs is missing. There is no Master tab then.
    master: Option<Master>,
}

/// Writes the settings files into the data folder, and pins the Master project. The hook
/// program is `odyn-cli`, next to the app's own program.
pub fn install(app: &App) -> Launcher {
    // No session is known here, so a status line of one project gives no space or timer.
    let owner = statusline::owner(statusline::config_dir().as_deref(), None);
    let home = app.path().home_dir();
    let (hooks, master) = match folders(app) {
        Ok((folder, cli)) => (
            Hooks::install(&folder, &cli, owner.as_ref()),
            home.map_err(io::Error::other).and_then(|home| {
                forget(app, &folder.join("master"));
                let models = app.state::<Registry>().models();
                Master::install(
                    &folder,
                    master::folder(&home),
                    &cli,
                    owner.as_ref(),
                    &models,
                )
            }),
        ),
        Err(error) => (
            Err(io::Error::new(error.kind(), error.to_string())),
            Err(error),
        ),
    };
    if let Err(error) = &hooks {
        eprintln!("Odyn starts Claude Code without its hooks, so agents show no status: {error}");
    }
    match &master {
        Ok(master) => drop(app.state::<Registry>().pin_master(&master.folder)),
        Err(error) => eprintln!("Odyn has no master agent: {error}"),
    }
    Launcher {
        hooks: hooks.ok(),
        socket: socket::default_address(),
        master: master.ok(),
    }
}

/// Removes the Master project of an earlier build, which worked in Odyn's data folder.
fn forget(app: &App, old: &Path) {
    let registry = app.state::<Registry>();
    let projects = registry.projects();
    if let Some(project) = projects.iter().find(|project| project.folder == old) {
        let _ = registry.remove_project(project.id, true);
    }
}

/// Odyn's data folder, and the program `odyn-cli` next to the app's own program.
fn folders(app: &App) -> io::Result<(PathBuf, PathBuf)> {
    let data = app.path().app_data_dir().map_err(io::Error::other)?;
    let program = std::env::current_exe()?;
    let program = program.canonicalize().unwrap_or(program);
    Ok((
        data,
        program.parent().unwrap_or(Path::new("")).join(PROGRAM),
    ))
}

impl Launcher {
    /// Claude Code in `folder`, with the hooks if they are still there.
    pub fn claude(&self, folder: &Path, choice: &Choice) -> io::Result<CommandBuilder> {
        if let Some(master) = self.master_of(folder) {
            return self.linked(master.launch(None, choice)?);
        }
        self.linked(launch::claude(folder, self.settings(), choice)?)
    }

    /// Claude Code in `folder`, with `task` as its first prompt.
    pub fn with_task(
        &self,
        folder: &Path,
        task: &str,
        choice: &Choice,
    ) -> io::Result<CommandBuilder> {
        if self.master_of(folder).is_some() {
            let message = "The master agent starts in its tab, with no task.";
            return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
        }
        self.linked(launch::with_task(folder, task, self.settings(), choice)?)
    }

    /// Claude Code in `folder`, with the conversation `id` continued.
    pub fn resume(&self, folder: &Path, id: &str, choice: &Choice) -> io::Result<CommandBuilder> {
        if let Some(master) = self.master_of(folder) {
            return self.linked(master.launch(Some(id), choice)?);
        }
        self.linked(launch::resume(folder, id, self.settings(), choice)?)
    }

    /// The master's Claude Code with a new conversation, and `first` as its first prompt.
    pub fn fresh_master(&self, first: Option<&str>, choice: &Choice) -> io::Result<CommandBuilder> {
        self.linked(self.the_master()?.fresh(first, choice)?)
    }

    /// Writes the master's instructions again with the owner's `models`.
    pub fn write_instructions(&self, models: &Models) -> io::Result<()> {
        self.the_master()?.write_instructions(models)
    }

    fn the_master(&self) -> io::Result<&Master> {
        let master = self.master.as_ref();
        master.ok_or_else(|| io::Error::other("Odyn has no master agent."))
    }

    /// What Odyn types into the master to ask it for a handoff.
    pub fn handoff_request(&self) -> Option<String> {
        self.master.as_ref().map(Master::handoff_request)
    }

    /// The master, when `folder` is its folder.
    fn master_of(&self, folder: &Path) -> Option<&Master> {
        self.master
            .as_ref()
            .filter(|master| master.folder == folder)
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
