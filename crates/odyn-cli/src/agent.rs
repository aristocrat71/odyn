//! `odyn-cli agent ...`: asks the app about its agents. It prints one line of JSON,
//! `{"data": ...}` or `{"error": "..."}`, and exits with 1 on an error. For a master whose
//! instructions changed after it started, the line also has a `notice`, once for each
//! version in a session.

use std::env;
use std::path::Path;
use std::time::Duration;

use odyn_core::SessionId;
use odyn_core::control::{Answer, Ask, Request};
use odyn_core::master;
use odyn_core::notice::SESSION_ENV;
use odyn_core::socket;

const NEW: [&str; 4] = ["--project", "--task", "--model", "--effort"];
const USAGE: &str = "usage: odyn-cli agent ping | list [--project P] [--status S] | show <id> | read <id> [--last N] | search <text> [--project P] | new --project P --task T [--model haiku|sonnet|opus|fable] [--effort low|medium|high|xhigh|max] | send <id> <text> | close <id> [--force] | handoff <text>";

/// How long a request may take before the program stops waiting.
const PATIENCE: Duration = Duration::from_secs(10);

pub fn run(args: &[String]) -> ! {
    let answer = match parse(args) {
        Ok(ask) => request(ask),
        Err(usage) => Answer::error(usage),
    };
    let mut line: serde_json::Value = serde_json::from_slice(&answer.to_line()).unwrap_or_default();
    if let Some(notice) = changed_instructions() {
        line["notice"] = notice.into();
    }
    println!("{line}");
    std::process::exit(matches!(answer, Answer::Error(_)) as i32);
}

fn changed_instructions() -> Option<String> {
    let path = env::var_os(master::INSTRUCTIONS_ENV)?;
    let started = env::var(master::VERSION_ENV).ok()?;
    match env::var(SESSION_ENV).ok().and_then(|id| id.parse().ok()) {
        Some(session) => master::changed_once(Path::new(&path), &started, session),
        None => master::changed(Path::new(&path), &started),
    }
}

fn parse(args: &[String]) -> Result<Ask, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["ping"] => Ok(Ask::Ping),
        ["list", rest @ ..] => {
            let mut options = options(rest, &["--project", "--status"])?.into_iter();
            let (project, status) = (options.next().flatten(), options.next().flatten());
            Ok(Ask::List { project, status })
        }
        ["show", id] => Ok(Ask::Show { id: agent_id(id)? }),
        ["read", id, rest @ ..] => {
            let last = options(rest, &["--last"])?.remove(0);
            let last = last.map(|last| last.parse().map_err(|_| USAGE.to_string()));
            Ok(Ask::Read {
                id: agent_id(id)?,
                last: last.transpose()?,
            })
        }
        ["search", text, rest @ ..] => Ok(Ask::Search {
            text: text.to_string(),
            project: options(rest, &["--project"])?.remove(0),
        }),
        ["new", rest @ ..] => match options(rest, &NEW)?.as_slice() {
            [Some(project), Some(task), model, effort] => Ok(Ask::New {
                project: project.clone(),
                task: task.clone(),
                model: model.clone(),
                effort: effort.clone(),
            }),
            _ => Err(USAGE.into()),
        },
        ["send", id, text @ ..] if !text.is_empty() => Ok(Ask::Send {
            id: agent_id(id)?,
            text: text.join(" "),
        }),
        ["handoff", text @ ..] if !text.is_empty() => Ok(Ask::Handoff {
            text: text.join(" "),
        }),
        ["close", id] => close(id, false),
        ["close", id, "--force"] | ["close", "--force", id] => close(id, true),
        _ => Err(USAGE.into()),
    }
}

fn close(id: &str, force: bool) -> Result<Ask, String> {
    Ok(Ask::Close {
        id: agent_id(id)?,
        force,
    })
}

fn agent_id(id: &str) -> Result<SessionId, String> {
    id.parse().map_err(|_| format!("{id} is not an agent id"))
}

/// The value of each of `names` in `args`, in the order of `names`.
fn options(args: &[&str], names: &[&str]) -> Result<Vec<Option<String>>, String> {
    let mut values = vec![None; names.len()];
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let at = names.iter().position(|name| name == arg).ok_or(USAGE)?;
        values[at] = Some(args.next().ok_or(USAGE)?.to_string());
    }
    Ok(values)
}

fn request(ask: Ask) -> Answer {
    let caller = env::var(SESSION_ENV).ok().and_then(|id| id.parse().ok());
    let request = Request { caller, ask };
    let Some(address) = crate::notify::address().map(|status| socket::control_address(&status))
    else {
        return Answer::error("Odyn has no address for this user: HOME is not set.");
    };
    let reply = match socket::ask(&address, &request.to_line(), PATIENCE) {
        Ok(reply) => reply,
        Err(error) => {
            let at = address.display();
            return Answer::error(format!(
                "Odyn does not run, or it does not answer at {at}: {error}"
            ));
        }
    };
    serde_json::from_slice(&reply).unwrap_or_else(|error| {
        Answer::error(format!(
            "Odyn gave an answer that is not understood: {error}"
        ))
    })
}
