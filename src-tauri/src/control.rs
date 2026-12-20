//! Starts the control socket for `odyn-cli agent`. The requests and answers are in `odyn-core`.

use odyn_core::card::{self, Full};
use odyn_core::choice::Choice;
use odyn_core::control::{self, Answer, Ask, Request};
use odyn_core::conversations::Conversations;
use odyn_core::socket::{self, Listener};
use odyn_core::status::Status;
use odyn_core::transcript::{self, Transcripts};
use odyn_core::{ProjectId, Registry, SessionId, SessionKind, handoff, statusline, steer};
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Duration;
use tauri::{App, AppHandle, Emitter, Manager, State};

use crate::hooks::Launcher;

/// The event that asks the page to start an agent: the page owns each terminal.
const BIRTH: &str = "agent-new";
/// The event that tells the page an agent was closed, so it drops the agent as its close does.
const CLOSED: &str = "agent-closed";
/// The messages that `read` gives when it is not told, and the most it gives.
const READ: usize = 10;
const MOST_READ: usize = 50;

/// How long a request waits for the page. `odyn-cli` waits a little longer.
const PAGE_PATIENCE: Duration = Duration::from_secs(8);
/// How long Odyn waits for the master's handoff. The page says "2 minutes".
const HANDOFF_PATIENCE: Duration = Duration::from_secs(120);

#[derive(Clone, Serialize)]
struct Birth {
    request: u64,
    project: ProjectId,
    task: String,
    spawned_by: Option<SessionId>,
    #[serde(flatten)]
    choice: Choice,
}

type Born = Result<SessionId, String>;

/// The requests to start an agent that wait for the page.
#[derive(Default)]
struct Births {
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, mpsc::Sender<Born>>>,
}

impl Births {
    fn waiting(&self) -> std::sync::MutexGuard<'_, HashMap<u64, mpsc::Sender<Born>>> {
        self.waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The one handoff that Odyn waits for, if any.
#[derive(Default)]
struct Handoffs(Mutex<Option<mpsc::Sender<String>>>);

impl Handoffs {
    fn waiting(&self) -> std::sync::MutexGuard<'_, Option<mpsc::Sender<String>>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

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
    app.manage(Births::default());
    app.manage(Handoffs::default());
    app.manage(Transcripts::default());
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
        Ask::Search { text, project } => {
            let cards = card::filter(cards(app), project.as_deref(), None);
            let (transcripts, config) = (app.state::<Transcripts>(), statusline::config_dir());
            let hits = card::search(cards, &text, &transcripts, config.as_deref());
            Answer::Data(json!(hits))
        }
        Ask::Read { id, last } => read(app, id, last.unwrap_or(READ).min(MOST_READ)),
        Ask::New {
            project,
            task,
            model,
            effort,
        } => match Choice::checked(model.as_deref(), effort.as_deref()) {
            Ok(choice) => start(app, request.caller, &project, task, choice),
            Err(sentence) => Answer::Error(sentence),
        },
        Ask::Send { id, text } => {
            let registry = app.state::<Registry>();
            match steer::send(&registry, request.caller, registry.master(), id, &text) {
                Ok(()) => Answer::Data(json!({ "sent": id })),
                Err(refusal) => Answer::Error(refusal),
            }
        }
        Ask::Handoff { text } => take_handoff(app, request.caller, &text),
        Ask::Close { id, force } => {
            let registry = app.state::<Registry>();
            match steer::close(&registry, request.caller, registry.master(), id, force) {
                Ok(()) => {
                    let _ = app.emit(CLOSED, json!({ "id": id }));
                    Answer::Data(json!({ "closed": id }))
                }
                Err(refusal) => Answer::Error(refusal),
            }
        }
    }
}

/// Gives the master's handoff to the relaunch that waits for it. A handoff that is too
/// large is refused, so the master can shorten it.
fn take_handoff(app: &AppHandle, caller: Option<SessionId>, text: &str) -> Answer {
    let registry = app.state::<Registry>();
    if caller.is_none() || caller != registry.master() {
        return Answer::error("Only the master agent gives a handoff.");
    }
    let handoffs = app.state::<Handoffs>();
    let mut waiting = handoffs.waiting();
    let Some(relaunch) = waiting.as_ref() else {
        return Answer::error("Odyn did not ask for a handoff.");
    };
    match handoff::checked(text) {
        Ok(text) => {
            let _ = relaunch.send(text);
            *waiting = None;
            Answer::Data(json!({ "handoff": "received" }))
        }
        Err(refusal) => Answer::Error(refusal),
    }
}

/// Asks the running master for a handoff, and waits for it. An error is a sentence for
/// the owner: the master does not run, is busy, or did not answer in time.
#[tauri::command]
pub async fn master_handoff(
    app: AppHandle,
    launcher: State<'_, Launcher>,
) -> Result<String, String> {
    let registry = app.state::<Registry>();
    let master = registry.master().ok_or("Odyn has no master agent.")?;
    let session = registry.get(master).ok_or("The master does not run.")?;
    let status = registry.reported(master).and_then(|known| known.status);
    if status.is_some_and(|report| matches!(report.status, Status::Working | Status::Waiting)) {
        return Err("The master is busy, so it could not write a handoff.".into());
    }
    let asked = launcher
        .handoff_request()
        .ok_or("Odyn has no master agent.")?;
    let (relaunch, handoff) = mpsc::channel();
    *app.state::<Handoffs>().waiting() = Some(relaunch);
    if let Err(error) = session.send_command(&asked) {
        *app.state::<Handoffs>().waiting() = None;
        return Err(error.to_string());
    }
    let waited =
        tauri::async_runtime::spawn_blocking(move || handoff.recv_timeout(HANDOFF_PATIENCE));
    let handoff = waited.await.map_err(|error| error.to_string())?;
    *app.state::<Handoffs>().waiting() = None;
    handoff.map_err(|_| "The master did not write a handoff within 2 minutes.".into())
}

fn read(app: &AppHandle, id: SessionId, last: usize) -> Answer {
    let registry = app.state::<Registry>();
    let info = registry
        .info(id)
        .filter(|info| info.kind == SessionKind::Agent);
    let Some(info) = info else {
        return Answer::error(format!("There is no agent {id}."));
    };
    let conversation = registry
        .reported(id)
        .and_then(|known| known.agent_session_id);
    let path = statusline::config_dir()
        .zip(conversation)
        .and_then(|(config, conversation)| {
            transcript::path_of(&config, &info.folder, &conversation)
        });
    let Some(path) = path else {
        return Answer::error(format!("\"{}\" has no conversation yet.", info.name));
    };
    let messages = app.state::<Transcripts>().last(&path, last);
    Answer::Data(json!({ "id": id, "name": info.name, "messages": messages }))
}

/// Asks the page to start the agent, and waits for its answer.
fn start(
    app: &AppHandle,
    caller: Option<SessionId>,
    project: &str,
    task: String,
    choice: Choice,
) -> Answer {
    let registry = app.state::<Registry>();
    let project = match steer::may_start(&registry, caller, registry.master(), project) {
        Ok(project) => project,
        Err(refusal) => return Answer::Error(refusal),
    };
    if task.trim().is_empty() {
        return Answer::error("The task is empty.");
    }
    let births = app.state::<Births>();
    let request = births.next.fetch_add(1, Ordering::SeqCst);
    let (born, wait) = mpsc::channel();
    births.waiting().insert(request, born);
    let spawned_by = caller;
    let asked = app.emit(
        BIRTH,
        Birth {
            request,
            project,
            task,
            spawned_by,
            choice,
        },
    );
    let result = asked.map_err(|error| error.to_string()).and_then(|()| {
        let late = "The page of Odyn did not start the agent in time.";
        wait.recv_timeout(PAGE_PATIENCE).unwrap_or(Err(late.into()))
    });
    births.waiting().remove(&request);
    match result.map(|id| cards(app).into_iter().find(|full| full.card.id == id)) {
        Ok(Some(full)) => Answer::Data(json!(full.card)),
        Ok(None) => Answer::error("The agent started and ended at once."),
        Err(sentence) => Answer::Error(sentence),
    }
}

/// The page's answer to an `agent-new` event: the new agent, or why it did not start.
#[tauri::command]
pub fn agent_born(app: AppHandle, request: u64, id: Option<SessionId>, error: Option<String>) {
    let born = id.ok_or_else(|| error.unwrap_or_else(|| "The agent did not start.".into()));
    let Some(births) = app.try_state::<Births>() else {
        return;
    };
    if let Some(waiting) = births.waiting().remove(&request) {
        let _ = waiting.send(born);
    }
}

fn cards(app: &AppHandle) -> Vec<Full> {
    let (registry, conversations) = (app.state::<Registry>(), app.state::<Conversations>());
    let (transcripts, config) = (app.state::<Transcripts>(), statusline::config_dir());
    card::all(&registry, &conversations, &transcripts, config.as_deref())
}
