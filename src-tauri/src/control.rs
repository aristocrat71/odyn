//! Starts the control socket for `odyn-cli agent`. The requests and answers are in `odyn-core`.

use odyn_core::control::{self, Answer, Ask, Request};
use odyn_core::socket::{self, Listener};
use serde_json::json;
use tauri::{App, AppHandle, Manager};

/// Tauri keeps one value per type, and the status listener is already kept.
struct Control {
    _listener: Listener,
}

/// Listens for requests for as long as the app runs.
pub fn listen(app: &App) {
    let Some(address) = socket::default_address().map(|status| socket::control_address(&status))
    else {
        return;
    };
    let handle = app.handle().clone();
    let listener = Listener::bind_control(&address, move |line| {
        control::serve(line, |request| respond(&handle, request))
    });
    match listener {
        Ok(listener) => {
            app.manage(Control {
                _listener: listener,
            });
        }
        Err(error) => eprintln!(
            "Odyn does not listen for agent commands at {}: {error}",
            address.display()
        ),
    }
}

fn respond(app: &AppHandle, request: Request) -> Answer {
    match request.ask {
        Ask::Ping => {
            let version = app.package_info().version.to_string();
            Answer::Data(json!({ "app": "odyn", "version": version }))
        }
    }
}
