//! Starts the listener for `odyn notify` and `odyn statusline`, and sends each change of a
//! session's status and details to the page. The socket and the status rules are in `odyn-core`.

use odyn_core::socket::{self, Listener};
use odyn_core::status::Report;
use odyn_core::{Details, Registry, SessionId};
use serde::Serialize;
use tauri::{App, Emitter, Manager};

use crate::attention::{Noted, Told};

/// The event that tells the page the new status of a session.
const STATUS: &str = "session-status";

/// `status` is null when the status is cleared: the session's program started again.
#[derive(Clone, Serialize)]
struct Change<'a> {
    id: SessionId,
    status: Option<&'a Report>,
}

/// The event that tells the page the folder, the model and the context use of a session.
const DETAILS: &str = "session-details";

/// `details` is null when they are cleared: the session's program started again.
#[derive(Clone, Serialize)]
struct Known<'a> {
    id: SessionId,
    details: Option<&'a Details>,
}

/// The event that tells the page that a session can be resumed: its conversation is known.
const RESUMABLE: &str = "session-resumable";

#[derive(Clone, Serialize)]
struct Resumable {
    id: SessionId,
    resumable: bool,
}

/// Listens for the status events of the hooks, for as long as the app runs. Without
/// a listener the panes still work, and only their status is missing.
pub fn listen(app: &App) {
    let handle = app.handle().clone();
    let (told, noted) = (Told::default(), Noted::default());
    app.state::<Registry>().watch_status(move |id, status| {
        let _ = handle.emit(STATUS, Change { id, status });
        told.status(&handle, id, status);
        noted.status(&handle, id, status);
    });
    let handle = app.handle().clone();
    app.state::<Registry>().watch_details(move |id, details| {
        let _ = handle.emit(DETAILS, Known { id, details });
    });
    let handle = app.handle().clone();
    app.state::<Registry>()
        .watch_resumable(move |id, resumable| {
            let _ = handle.emit(RESUMABLE, Resumable { id, resumable });
        });
    let Some(address) = socket::default_address() else {
        return;
    };
    let handle = app.handle().clone();
    let listener = Listener::bind(&address, move |message| {
        let registry = handle.state::<Registry>();
        registry.notify(message).map_err(|error| error.to_string())
    });
    match listener {
        // Tauri keeps the listener, and so its thread, until the process ends.
        Ok(listener) => {
            app.manage(listener);
        }
        // Another Odyn that runs keeps the socket. This one gets no status.
        Err(error) => eprintln!(
            "Odyn does not listen for agent status at {}: {error}",
            address.display()
        ),
    }
}
