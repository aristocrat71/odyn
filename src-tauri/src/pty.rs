//! Tauri commands for the sessions. The sessions and their logic are in `odyn-core`.

use crate::hooks::Launcher;
use odyn_core::launch::{self, StartFailure};
use odyn_core::{Exit, ProjectId, Refused, Registry, Session, SessionId, SessionInfo, Size};
use serde::Serialize;
use std::io;
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};

/// How a session ended. `code` is null when a signal ended the program, and
/// `failure` is set when the shell could not start Claude Code at all.
#[derive(Clone, Serialize)]
pub struct Ended {
    code: Option<i32>,
    failure: Option<StartFailure>,
}

fn send_output(channel: Channel<InvokeResponseBody>) -> impl FnMut(Vec<u8>) + Send + 'static {
    move |bytes| {
        let _ = channel.send(InvokeResponseBody::Raw(bytes));
    }
}

fn send_exit(channel: Channel<Ended>) -> impl FnOnce(Exit) + Send + 'static {
    move |exit| {
        let failure = launch::start_failure(exit);
        let code = exit.code;
        let _ = channel.send(Ended { code, failure });
    }
}

fn shell_error(error: io::Error) -> String {
    let shell = launch::login_shell();
    format!("The shell {shell} could not be started: {error}")
}

fn with<T>(
    registry: &Registry,
    id: SessionId,
    f: impl FnOnce(&Session) -> io::Result<T>,
) -> Result<T, String> {
    let session = registry.get(id).ok_or("no such session")?;
    f(&session).map_err(|error| error.to_string())
}

/// Starts Claude Code as a new session of `project`, in the project's folder. Output
/// arrives on `on_output` as raw bytes. An error is a sentence for the owner.
#[tauri::command]
pub fn pty_start(
    registry: State<Registry>,
    launcher: State<Launcher>,
    project: ProjectId,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Ended>,
) -> Result<SessionInfo, String> {
    let project = registry
        .project(project)
        .ok_or(Refused::NoSuchProject.to_string())?;
    let command = launcher
        .claude(&project.folder)
        .map_err(|error| error.to_string())?;
    let (output, exit) = (send_output(on_output), send_exit(on_exit));
    registry
        .create(project.id, command, Size { rows, cols }, output, exit)
        .map_err(shell_error)
}

/// Starts Claude Code in a session with no running program, in the same folder.
#[tauri::command]
pub fn pty_restart(
    registry: State<Registry>,
    launcher: State<Launcher>,
    id: SessionId,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Ended>,
) -> Result<SessionInfo, String> {
    let info = registry.info(id).ok_or("no such session")?;
    let command = launcher
        .claude(&info.folder)
        .map_err(|error| error.to_string())?;
    let (output, exit) = (send_output(on_output), send_exit(on_exit));
    registry
        .restart(id, command, Size { rows, cols }, output, exit)
        .map_err(shell_error)
}

#[tauri::command]
pub fn pty_list(registry: State<Registry>) -> Vec<SessionInfo> {
    registry.list()
}

/// Renames a session. An error is a sentence for the owner.
#[tauri::command]
pub fn pty_rename(
    registry: State<Registry>,
    id: SessionId,
    name: String,
) -> Result<SessionInfo, String> {
    let renamed = registry.rename_session(id, &name);
    renamed.map_err(|refused| refused.to_string())
}

/// Sends key bytes to the session. Some keys change its status: no hook reports them.
#[tauri::command]
pub fn pty_write(registry: State<Registry>, id: SessionId, data: String) -> Result<(), String> {
    with(&registry, id, |session| session.write(data.as_bytes()))?;
    registry.keys_sent(id, data.as_bytes());
    Ok(())
}

/// Sends a talk bar command: one bracketed paste, then Enter.
#[tauri::command]
pub fn pty_send(registry: State<Registry>, id: SessionId, text: String) -> Result<(), String> {
    with(&registry, id, |session| session.send_command(&text))
}

/// Types the paths of files that were dropped on the window.
#[tauri::command]
pub fn pty_drop(
    registry: State<Registry>,
    id: SessionId,
    paths: Vec<String>,
) -> Result<(), String> {
    with(&registry, id, |session| session.drop_paths(&paths))
}

#[tauri::command]
pub fn pty_resize(
    registry: State<Registry>,
    id: SessionId,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    with(&registry, id, |session| session.resize(Size { rows, cols }))
}

/// Closes the session: stops its program and removes it. The other sessions stay.
#[tauri::command]
pub fn pty_stop(registry: State<Registry>, id: SessionId) {
    registry.close(id);
}

/// Stops every program and gives the sessions, all stopped. A page that loads calls
/// this: after a reload it cannot show the output of a program that still runs.
#[tauri::command]
pub fn pty_stop_all(registry: State<Registry>) -> Vec<SessionInfo> {
    registry.stop_all();
    registry.list()
}
