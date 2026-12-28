//! Tauri commands for the sessions. The sessions and their logic are in `odyn-core`.

use crate::hooks::Launcher;
use odyn_core::choice::Choice;
use odyn_core::handoff;
use odyn_core::launch::{self, StartFailure};
use odyn_core::{Exit, ProjectId, Refused, Registry, Session, SessionId};
use odyn_core::{SessionInfo, Size};
use serde::Serialize;
use std::io;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State};

/// How a session ended. `code` is null when a signal ended the program, and
/// `failure` is set when the shell could not start Claude Code at all.
#[derive(Clone, Serialize)]
pub struct Ended {
    code: Option<i32>,
    failure: Option<StartFailure>,
    /// Claude Code was asked to continue a conversation, and refused it.
    resume_failed: bool,
}

fn send_output(channel: Channel<InvokeResponseBody>) -> impl FnMut(Vec<u8>) + Send + 'static {
    move |bytes| {
        let _ = channel.send(InvokeResponseBody::Raw(bytes));
    }
}

fn send_exit(channel: Channel<Ended>) -> impl FnOnce(Exit) + Send + 'static {
    move |exit| {
        let _ = channel.send(ended(exit, false));
    }
}

fn ended(exit: Exit, resume_failed: bool) -> Ended {
    let failure = launch::start_failure(exit);
    let code = exit.code;
    Ended {
        code,
        failure,
        resume_failed,
    }
}

/// The exit of a program that was started to continue a conversation of session `id`.
fn send_resume_exit(
    channel: Channel<Ended>,
    app: AppHandle,
    id: SessionId,
) -> impl FnOnce(Exit) + Send + 'static {
    move |exit| {
        let reported = app.state::<Registry>().reported(id);
        let heard = reported.is_some_and(|reported| launch::heard(reported.last_event.as_ref()));
        let _ = channel.send(ended(exit, launch::resume_failed(exit, heard)));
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
/// arrives on `on_output` as raw bytes. With `conversation`, that saved one goes on;
/// with `task`, that is the first prompt. `spawned_by` is the master agent that asked,
/// and `model` and `effort` are what it picked.
/// An error is a sentence for the owner.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn pty_start(
    registry: State<Registry>,
    launcher: State<Launcher>,
    project: ProjectId,
    conversation: Option<String>,
    task: Option<String>,
    spawned_by: Option<SessionId>,
    model: Option<String>,
    effort: Option<String>,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Ended>,
) -> Result<SessionInfo, String> {
    let project = registry
        .project(project)
        .ok_or(Refused::NoSuchProject.to_string())?;
    registry
        .may_add_agent(project.id)
        .map_err(|refused| refused.to_string())?;
    let choice = Choice::checked(model.as_deref(), effort.as_deref())?;
    let command = match (&conversation, &task) {
        (Some(id), _) => launcher.resume(&project.folder, id, &choice),
        (None, Some(task)) => launcher.with_task(&project.folder, task, &choice),
        (None, None) => launcher.claude(&project.folder, &choice),
    };
    let command = command.map_err(|error| error.to_string())?;
    let (output, exit) = (send_output(on_output), send_exit(on_exit));
    let size = Size { rows, cols };
    let created = match spawned_by {
        Some(master) => {
            registry.create_child(project.id, master, choice, command, size, output, exit)
        }
        None => registry.create(project.id, command, size, output, exit),
    };
    created.map_err(shell_error)
}

/// Starts the login shell as a new terminal of `project`, in the project's folder.
#[tauri::command]
pub fn shell_start(
    registry: State<Registry>,
    project: ProjectId,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Ended>,
) -> Result<SessionInfo, String> {
    let project = registry
        .project(project)
        .ok_or(Refused::NoSuchProject.to_string())?;
    let command = launch::shell(&project.folder).map_err(|error| error.to_string())?;
    // A shell's own exit code says nothing about a program that could not start.
    let exit = move |exit: Exit| {
        let (code, failure) = (exit.code, None);
        let resume_failed = false;
        let _ = on_exit.send(Ended {
            code,
            failure,
            resume_failed,
        });
    };
    let output = send_output(on_output);
    registry
        .create_shell(project.id, command, Size { rows, cols }, output, exit)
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
        .claude(&info.folder, &info.choice)
        .map_err(|error| error.to_string())?;
    let (output, exit) = (send_output(on_output), send_exit(on_exit));
    registry
        .restart(id, command, Size { rows, cols }, output, exit)
        .map_err(shell_error)
}

/// Stops the master agent's program and starts it again with a new conversation, with
/// the instructions and settings as they are now, and the old master's `handoff` if there
/// is one. The old conversation stays saved.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn pty_relaunch_master(
    registry: State<Registry>,
    launcher: State<Launcher>,
    id: SessionId,
    handoff: Option<String>,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Ended>,
) -> Result<SessionInfo, String> {
    if registry.master() != Some(id) {
        return Err("Only the master agent starts again with a new conversation.".into());
    }
    let first = handoff.as_deref().map(handoff::checked).transpose()?;
    let first = first.as_deref().map(handoff::first_prompt);
    let choice = registry.models().master.choice();
    let command = launcher
        .fresh_master(first.as_deref(), &choice)
        .map_err(|error| error.to_string())?;
    registry.stop(id);
    let (output, exit) = (send_output(on_output), send_exit(on_exit));
    registry
        .restart(id, command, Size { rows, cols }, output, exit)
        .map_err(shell_error)
}

/// Starts Claude Code in a session with no running program, with the saved conversation
/// of the session continued. An error is a sentence for the owner.
#[tauri::command]
pub fn pty_resume(
    app: AppHandle,
    launcher: State<Launcher>,
    id: SessionId,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Ended>,
) -> Result<SessionInfo, String> {
    let registry = app.state::<Registry>();
    let info = registry.info(id).ok_or("no such session")?;
    let conversation = registry
        .reported(id)
        .and_then(|known| known.agent_session_id);
    let conversation = conversation.ok_or("Odyn has no saved conversation for this agent.")?;
    let command = launcher
        .resume(&info.folder, &conversation, &info.choice)
        .map_err(|error| error.to_string())?;
    let exit = send_resume_exit(on_exit, app.clone(), id);
    let output = send_output(on_output);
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

/// Gives text to the session as one paste, with no Enter.
#[tauri::command]
pub fn pty_paste(registry: State<Registry>, id: SessionId, text: String) -> Result<(), String> {
    with(&registry, id, |session| {
        session.write(&odyn_core::paste::paste_bytes(&text))
    })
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

/// Closes a running agent: stops its program and keeps the agent, stopped.
#[tauri::command]
pub fn pty_close_agent(registry: State<Registry>, id: SessionId) {
    if registry.master() != Some(id) {
        registry.stop(id);
    }
}

/// Removes the session, and stops its program if it runs. The other sessions stay.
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
