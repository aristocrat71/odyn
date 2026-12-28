#![cfg(unix)]

//! `agent send`, `agent close` and their safety rules, on a registry with programs that echo their input.

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use odyn_core::steer::{MAX_CHILDREN, close, may_act, may_start, send};
use odyn_core::{AttentionReason, CommandBuilder, Event, EventId, EventKind, Notice};
use odyn_core::{Registry, RunState, SessionId, SessionInfo, Size, Timestamp};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(10);

fn cat() -> CommandBuilder {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "cat"]);
    command
}

fn agent(registry: &Registry, project: odyn_core::ProjectId) -> (SessionId, Receiver<Vec<u8>>) {
    let (tx, rx) = mpsc::channel();
    let output = move |bytes| {
        let _ = tx.send(bytes);
    };
    let info = registry
        .create(project, cat(), SIZE, output, |_| {})
        .unwrap();
    (info.id, rx)
}

/// All output until `text` appears, or until `wait` is over.
fn seen(output: &Receiver<Vec<u8>>, text: &str, wait: Duration) -> bool {
    let (end, mut all) = (Instant::now() + wait, Vec::new());
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        let Ok(bytes) = output.recv_timeout(left) else {
            break;
        };
        all.extend(bytes);
        if String::from_utf8_lossy(&all).contains(text) {
            return true;
        }
    }
    false
}

fn ask_permission(registry: &Registry, session: SessionId) {
    let kind = EventKind::NeedsAttention {
        reason: AttentionReason::Permission,
    };
    report(registry, session, kind);
}

fn report(registry: &Registry, session: SessionId, kind: EventKind) {
    let (id, at) = (EventId::generate(), Timestamp::now());
    let event = Event {
        id,
        session,
        at,
        kind,
    };
    let notice = Notice {
        event,
        agent_session_id: None,
    };
    registry.notify(&notice.to_line()).unwrap();
}

#[test]
fn only_the_owner_and_the_master_may_act() {
    let (master, child) = (SessionId::generate(), SessionId::generate());
    assert!(may_act(None, None).is_ok());
    assert!(may_act(None, Some(master)).is_ok());
    assert!(may_act(Some(master), Some(master)).is_ok());
    assert!(may_act(Some(child), Some(master)).is_err());
    assert!(may_act(Some(child), None).is_err());
}

#[test]
fn a_message_arrives_in_its_agent_and_nowhere_else() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp")).id;
    let (one, one_output) = agent(&registry, project);
    let (_two, two_output) = agent(&registry, project);

    send(&registry, None, None, one, "hello one").unwrap();
    assert!(seen(&one_output, "hello one", TIMEOUT));
    assert!(!seen(&two_output, "hello one", Duration::from_millis(300)));
    registry.stop_all();
}

#[test]
fn a_permission_prompt_an_agent_caller_and_a_stopped_agent_are_refused() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp")).id;
    let (one, output) = agent(&registry, project);
    let (master, _) = agent(&registry, project);

    ask_permission(&registry, one);
    let refused = send(&registry, Some(master), Some(master), one, "yes").unwrap_err();
    assert!(refused.contains("permission"), "{refused}");
    let refused = send(&registry, Some(one), Some(master), master, "hi").unwrap_err();
    assert!(refused.contains("Only the master"), "{refused}");
    assert!(send(&registry, Some(master), Some(master), master, "hi").is_err());
    assert!(send(&registry, None, None, SessionId::generate(), "hi").is_err());
    assert!(!seen(&output, "yes", Duration::from_millis(300)));

    registry.stop_all();
    let refused = send(&registry, None, None, master, "hi").unwrap_err();
    assert!(refused.contains("not running"), "{refused}");
}

#[test]
fn a_start_finds_its_project_and_the_master_runs_at_most_eight_children() {
    let registry = Registry::default();
    let tablo = registry.add_project(Path::new("/tmp"));
    let (master, _) = agent(&registry, tablo.id);
    let (child, _) = agent(&registry, tablo.id);

    let name = tablo.name.to_uppercase();
    assert_eq!(may_start(&registry, None, None, &name), Ok(tablo.id));
    let id = tablo.id.to_string();
    assert_eq!(
        may_start(&registry, Some(master), Some(master), &id),
        Ok(tablo.id)
    );
    let refused = may_start(&registry, None, None, "nowhere").unwrap_err();
    assert!(refused.contains(&tablo.name), "{refused}");
    assert!(may_start(&registry, Some(child), Some(master), &name).is_err());

    assert_eq!(MAX_CHILDREN, 8);
    for _ in 0..MAX_CHILDREN {
        let started = registry.create_child(
            tablo.id,
            master,
            Default::default(),
            cat(),
            SIZE,
            |_| {},
            |_| {},
        );
        started.unwrap();
    }
    let refused = may_start(&registry, Some(master), Some(master), &name).unwrap_err();
    assert!(
        refused.contains("8 agents that the master started already run"),
        "{refused}"
    );
    assert!(may_start(&registry, None, Some(master), &name).is_ok());
    registry.stop_all();
}

#[test]
fn a_close_stops_an_idle_agent_and_keeps_it_in_the_list() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp")).id;
    let (one, _) = agent(&registry, project);
    let (master, _) = agent(&registry, project);
    let before = registry.info(one).unwrap();

    let refused = close(&registry, Some(one), Some(master), master, true).unwrap_err();
    assert!(refused.contains("Only the master"), "{refused}");
    let refused = close(&registry, None, Some(master), master, true).unwrap_err();
    assert!(refused.contains("master agent cannot"), "{refused}");
    close(&registry, Some(master), Some(master), one, false).unwrap();
    let state = RunState::Stopped;
    assert_eq!(registry.info(one), Some(SessionInfo { state, ..before }));
    assert!(registry.get(one).is_none());
    let refused = close(&registry, None, None, one, false).unwrap_err();
    assert!(refused.contains("already ended"), "{refused}");
    // The × on a stopped agent still removes it.
    assert!(registry.close(one));
    let refused = close(&registry, None, None, one, false).unwrap_err();
    assert!(refused.contains("no agent"), "{refused}");

    registry.stop_all();
    let refused = close(&registry, None, None, master, false).unwrap_err();
    assert!(refused.contains("already ended"), "{refused}");
}

#[test]
fn a_busy_agent_needs_force_and_a_permission_prompt_is_the_owners() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp")).id;
    let (working, _) = agent(&registry, project);
    let (asking, _) = agent(&registry, project);
    let (master, _) = agent(&registry, project);
    let name = String::from("Bash");
    report(&registry, working, EventKind::ToolStarted { name });
    ask_permission(&registry, asking);

    let refused = close(&registry, Some(master), Some(master), working, false).unwrap_err();
    assert!(
        refused.contains("is working") && refused.contains("--force"),
        "{refused}"
    );
    close(&registry, Some(master), Some(master), working, true).unwrap();
    for force in [false, true] {
        let refused = close(&registry, Some(master), Some(master), asking, force).unwrap_err();
        assert!(refused.contains("permission"), "{refused}");
    }
    let refused = close(&registry, None, Some(master), asking, false).unwrap_err();
    assert!(refused.contains("--force"), "{refused}");
    close(&registry, None, Some(master), asking, true).unwrap();
    let runs = |id| registry.info(id).unwrap().state == RunState::Running;
    assert_eq!([working, asking, master].map(runs), [false, false, true]);
    registry.stop_all();
}

#[test]
fn a_master_started_again_keeps_its_children_and_their_cap() {
    let registry = Registry::default();
    let tablo = registry.add_project(Path::new("/tmp"));
    registry.pin_master(&std::env::temp_dir());
    let master = registry.master().unwrap();
    assert!(!registry.stop(master));
    registry
        .restart(master, cat(), SIZE, |_| {}, |_| {})
        .unwrap();
    let (tx, output) = mpsc::channel();
    let mut children = Vec::new();
    for at in 0..MAX_CHILDREN {
        let tx = tx.clone();
        let on_output = move |bytes| drop((at == 0).then(|| tx.send(bytes)));
        let child = registry.create_child(
            tablo.id,
            master,
            Default::default(),
            cat(),
            SIZE,
            on_output,
            |_| {},
        );
        children.push(child.unwrap().id);
    }

    assert!(registry.stop(master));
    let stopped = registry.info(master).unwrap();
    assert_eq!(stopped.state, RunState::Stopped);
    assert!(!registry.stop(master));
    registry
        .restart(master, cat(), SIZE, |_| {}, |_| {})
        .unwrap();
    assert_eq!(registry.master(), Some(master));
    let running = |id| registry.info(id).unwrap().state == RunState::Running;
    assert!(children.iter().all(|child| running(*child)));
    let refused = may_start(&registry, Some(master), Some(master), &tablo.name).unwrap_err();
    assert!(refused.contains("already run"), "{refused}");

    send(
        &registry,
        Some(master),
        Some(master),
        children[0],
        "still here",
    )
    .unwrap();
    assert!(seen(&output, "still here", TIMEOUT));
    close(&registry, Some(master), Some(master), children[1], false).unwrap();
    assert!(may_start(&registry, Some(master), Some(master), &tablo.name).is_ok());
    // The exit of the stopped program came after the new start, and changed nothing.
    assert!(running(master));
    registry.stop_all();
}
