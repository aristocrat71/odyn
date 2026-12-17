//! Starts the control socket for `odyn-cli agent`. The requests and answers are in `odyn-core`.

use odyn_core::card::{self, Full};
use odyn_core::control::{self, Answer, Ask, Request};
use odyn_core::conversations::Conversations;
use odyn_core::socket::{self, Listener};
use odyn_core::{Registry, SessionId, statusline, steer};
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
        Ask::List { project, status } => {
            let cards = card::filter(cards(app), project.as_deref(), status.as_deref());
            let short: Vec<_> = cards.into_iter().map(|full| full.card).collect();
            Answer::Data(json!(short))
        }
        Ask::Show { id } => match cards(app).into_iter().find(|full| full.card.id == id) {
            Some(full) => Answer::Data(json!(full)),
            None => Answer::error(format!("There is no agent {id}.")),
        },
        Ask::Send { id, text } => {
            let registry = app.state::<Registry>();
            match steer::send(&registry, request.caller, master(), id, &text) {
                Ok(()) => Answer::Data(json!({ "sent": id })),
                Err(refusal) => Answer::Error(refusal),
            }
        }
    }
}

/// There is no master agent yet, so every agent is refused.
fn master() -> Option<SessionId> {
    None
}

fn cards(app: &AppHandle) -> Vec<Full> {
    let (registry, conversations) = (app.state::<Registry>(), app.state::<Conversations>());
    card::all(
        &registry,
        &conversations,
        statusline::config_dir().as_deref(),
    )
}
