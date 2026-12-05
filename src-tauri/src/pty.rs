//! Tauri commands for the terminal pane. The session logic is in `odyn-core`.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use odyn_core::{Session, SessionId, Size, default_shell};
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

/// Starts the default shell. Output arrives on `on_output` as raw bytes, and
/// the exit code on `on_exit` (null when a signal ended the program).
#[tauri::command]
pub fn pty_start(
    sessions: State<Sessions>,
    cols: u16,
    rows: u16,
    on_output: Channel<InvokeResponseBody>,
    on_exit: Channel<Option<i32>>,
) -> Result<SessionId, String> {
    let output = move |bytes| {
        let _ = on_output.send(InvokeResponseBody::Raw(bytes));
    };
    let exit = move |exit: odyn_core::Exit| {
        let _ = on_exit.send(exit.code);
    };
    let session = Session::start(default_shell(), Size { rows, cols }, output, exit)
        .map_err(|error| error.to_string())?;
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
