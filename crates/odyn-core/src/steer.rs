//! Requests that act on agents, with their safety rules. A caller without a session is
//! the owner, in a terminal or a script. Of the agents, only the master may act.

use crate::registry::{RunState, SessionKind};
use crate::{AttentionReason, ProjectId, Registry, SessionId};

/// Refuses an agent that is not the master. This stops accidents, not a determined program.
pub fn may_act(caller: Option<SessionId>, master: Option<SessionId>) -> Result<(), String> {
    match caller {
        Some(caller) if Some(caller) != master => {
            Err("Only the master agent may start agents or send to them.".into())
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
    let info = registry
        .info(target)
        .filter(|info| info.kind == SessionKind::Agent);
    let info = info.ok_or(format!("There is no agent {target}."))?;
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

/// The most children of the master that may run at once.
pub const MAX_CHILDREN: usize = 4;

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
