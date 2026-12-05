//! Starts the listener for `odyn notify`. The socket and its rules are in `odyn-core`.

use odyn_core::Registry;
use odyn_core::socket::{self, Listener};
use tauri::{App, Manager};

/// Listens for the status events of the hooks, for as long as the app runs. Without
/// a listener the panes still work, and only their status is missing.
pub fn listen(app: &App) {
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
