//! Starts the listener for `odyn notify`, and sends each change of a session's status
//! to the page. The socket and the status rules are in `odyn-core`.

use odyn_core::socket::{self, Listener};
use odyn_core::status::Report;
use odyn_core::{Registry, SessionId};
use serde::Serialize;
use tauri::{App, Emitter, Manager};

/// The event that tells the page the new status of a session.
const STATUS: &str = "session-status";

/// `status` is null when the status is cleared: the session's program started again.
#[derive(Clone, Serialize)]
struct Change<'a> {
    id: SessionId,
    status: Option<&'a Report>,
}

/// Listens for the status events of the hooks, for as long as the app runs. Without
/// a listener the panes still work, and only their status is missing.
pub fn listen(app: &App) {
    let handle = app.handle().clone();
    app.state::<Registry>().watch_status(move |id, status| {
        let _ = handle.emit(STATUS, Change { id, status });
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
