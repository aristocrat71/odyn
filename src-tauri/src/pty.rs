//! Tauri commands for the terminal pane. The session logic is in `odyn-core`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use odyn_core::launch::{self, StartFailure};
use odyn_core::{Session, SessionId, Size};
use serde::Serialize;
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};

/// Every running session. Removing a session stops its program.
#[derive(Default)]
pub struct Sessions(Mutex<HashMap<SessionId, Session>>);

impl Sessions {
    pub fn stop_all(&self) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    fn with<T>(
        &self,
        id: SessionId,
        f: impl FnOnce(&Session) -> std::io::Result<T>,
    ) -> Result<T, String> {
        let sessions = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let session = sessions.get(&id).ok_or("no such session")?;
        f(session).map_err(|error| error.to_string())
    }
}

/// How a session ended. `code` is null when a signal ended the program, and
/// `failure` is set when the shell could not start Claude Code at all.
#[derive(Clone, Serialize)]
pub struct Ended {
    code: Option<i32>,
    failure: Option<StartFailure>,
}

/// Starts Claude Code in `folder`. Output arrives on `on_output` as raw bytes.
/// An error is a sentence for the owner.
#[tauri::command]
pub fn pty_start(
    sessions: State<Sessions>,
    folder: String,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Ended>,
) -> Result<SessionId, String> {
    let command = launch::claude(Path::new(&folder)).map_err(|error| error.to_string())?;
    let output = move |bytes| {
        let _ = on_output.send(InvokeResponseBody::Raw(bytes));
    };
    let exit = move |exit: odyn_core::Exit| {
        let failure = launch::start_failure(exit);
        let code = exit.code;
        let _ = on_exit.send(Ended { code, failure });
    };
    let session = Session::start(command, Size { rows, cols }, output, exit).map_err(|error| {
        let shell = launch::login_shell();
        format!("The shell {shell} could not be started: {error}")
    })?;
    let id = SessionId::generate();
    let mut sessions = sessions.0.lock().unwrap_or_else(PoisonError::into_inner);
    sessions.insert(id, session);
    Ok(id)
}

/// Sends key bytes to the session.
#[tauri::command]
pub fn pty_write(sessions: State<Sessions>, id: SessionId, data: String) -> Result<(), String> {
    sessions.with(id, |session| session.write(data.as_bytes()))
}

/// Sends a talk bar command: one bracketed paste, then Enter.
#[tauri::command]
pub fn pty_send(sessions: State<Sessions>, id: SessionId, text: String) -> Result<(), String> {
    sessions.with(id, |session| session.send_command(&text))
}

/// Types the paths of files that were dropped on the window.
#[tauri::command]
pub fn pty_drop(
    sessions: State<Sessions>,
    id: SessionId,
    paths: Vec<String>,
) -> Result<(), String> {
    sessions.with(id, |session| session.drop_paths(&paths))
}

#[tauri::command]
pub fn pty_resize(
    sessions: State<Sessions>,
    id: SessionId,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    sessions.with(id, |session| session.resize(Size { rows, cols }))
}

#[tauri::command]
pub fn pty_stop(sessions: State<Sessions>, id: SessionId) {
    let mut sessions = sessions.0.lock().unwrap_or_else(PoisonError::into_inner);
    sessions.remove(&id);
}
