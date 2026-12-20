//! Requests that act on agents, with their safety rules. A caller without a session is
//! the owner, in a terminal or a script. Of the agents, only the master may act.

use crate::registry::{RunState, SessionInfo, SessionKind};
use crate::status::Status;
use crate::{AttentionReason, ProjectId, Registry, SessionId};

/// Refuses an agent that is not the master. This stops accidents, not a determined program.
pub fn may_act(caller: Option<SessionId>, master: Option<SessionId>) -> Result<(), String> {
    match caller {
        Some(caller) if Some(caller) != master => {
            Err("Only the master agent may start, send to or close agents.".into())
        }
        _ => Ok(()),
    }
}

/// Sends `text` to the agent `target` as the input bar does: one paste, then Enter.
pub fn send(
    registry: &Registry,
    caller: Option<SessionId>,
    master: Option<SessionId>,
    target: SessionId,
    text: &str,
) -> Result<(), String> {
    may_act(caller, master)?;
    if text.trim().is_empty() {
        return Err("The message is empty.".into());
    }
    let info = agent(registry, target)?;
    if Some(target) == caller {
        return Err("An agent cannot send to itself.".into());
    }
    if info.state != RunState::Running {
        return Err(format!(
            "\"{}\" is not running. The owner can resume it.",
            info.name
        ));
    }
    let report = registry
        .reported(target)
        .and_then(|reported| reported.status);
    if report.is_some_and(|report| report.reason == Some(AttentionReason::Permission)) {
        let refusal = "waits for a permission, and only the owner answers that";
        return Err(format!("\"{}\" {refusal}.", info.name));
    }
    let session = registry
        .get(target)
        .ok_or(format!("There is no agent {target}."))?;
    session
        .send_command(text)
        .map_err(|error| error.to_string())
}

/// Closes the agent `target` as the owner's close button does: its program stops, it
/// leaves the list, and its conversation stays in Claude Code to be resumed.
pub fn close(
    registry: &Registry,
    caller: Option<SessionId>,
    master: Option<SessionId>,
    target: SessionId,
    force: bool,
) -> Result<(), String> {
    may_act(caller, master)?;
    let info = agent(registry, target)?;
    let name = &info.name;
    if Some(target) == master {
        return Err("The master agent cannot be closed.".into());
    }
    if info.state != RunState::Running {
        return Err(format!(
            "\"{name}\" already ended. Its conversation is kept."
        ));
    }
    let report = registry.reported(target).and_then(|known| known.status);
    let asks =
        report.as_ref().and_then(|report| report.reason) == Some(AttentionReason::Permission);
    // As with `send`, a permission prompt is the owner's: only the owner may force it.
    if asks && !(force && caller.is_none()) {
        let hint = if caller.is_none() {
            " Add --force to close it anyway."
        } else {
            ""
        };
        let refusal = "waits for a permission, and only the owner answers that";
        return Err(format!("\"{name}\" {refusal}.{hint}"));
    }
    if !force && report.is_some_and(|report| report.status == Status::Working) {
        return Err(format!(
            "\"{name}\" is working. Add --force to close it anyway."
        ));
    }
    match registry.close(target) {
        true => Ok(()),
        false => Err(format!("There is no agent {target}.")),
    }
}

fn agent(registry: &Registry, id: SessionId) -> Result<SessionInfo, String> {
    let info = registry
        .info(id)
        .filter(|info| info.kind == SessionKind::Agent);
    info.ok_or(format!("There is no agent {id}."))
}

/// The most children of the master that may run at once.
pub const MAX_CHILDREN: usize = 8;

/// The project in which `caller` may start an agent: `project` is its name or its id.
pub fn may_start(
    registry: &Registry,
    caller: Option<SessionId>,
    master: Option<SessionId>,
    project: &str,
) -> Result<ProjectId, String> {
    may_act(caller, master)?;
    if let Some(master) = caller {
        let running = registry
            .list()
            .into_iter()
            .filter(|info| info.spawned_by == Some(master) && info.state == RunState::Running);
        if running.count() >= MAX_CHILDREN {
            let cap = format!("{MAX_CHILDREN} agents that the master started already run");
            return Err(format!("{cap}. Wait until one ends, or ask the owner."));
        }
    }
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let projects = registry.projects();
    let found = projects.iter().find(|p| same(&p.id.to_string(), project));
    let found = found.or_else(|| projects.iter().find(|p| same(&p.name, project)));
    found.map(|project| project.id).ok_or_else(|| {
        let names: Vec<_> = projects
            .iter()
            .map(|project| project.name.as_str())
            .collect();
        format!(
            "There is no project {project}. The projects are: {}.",
            names.join(", ")
        )
    })
}
