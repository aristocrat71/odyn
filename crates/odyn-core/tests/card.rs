#![cfg(unix)]

use std::path::Path;

use odyn_core::card::{self, Full};
use odyn_core::conversations::{Conversation, Conversations};
use odyn_core::status::{Report, Status};
use odyn_core::{AttentionReason, CommandBuilder, Details, Project, Registry, Reported};
use odyn_core::{RunState, SessionInfo, SessionKind, Size};
use serde_json::json;

const SESSION: &str = "019ae8a4-3c00-7000-8000-000000000001";
const PROJECT: &str = "019ae8a4-3c00-7000-8000-000000000003";
const AT: &str = "2026-12-17T09:00:00Z";

fn project() -> Project {
    Project {
        id: PROJECT.parse().unwrap(),
        name: "tablo".into(),
        folder: "/work/tablo".into(),
        created_at: AT.parse().unwrap(),
    }
}

fn info(state: RunState) -> SessionInfo {
    SessionInfo {
        id: SESSION.parse().unwrap(),
        project: PROJECT.parse().unwrap(),
        kind: SessionKind::Agent,
        name: "Fix resize".into(),
        folder: "/work/tablo".into(),
        created_at: AT.parse().unwrap(),
        state,
        resumable: true,
        spawned_by: None,
    }
}

fn reported() -> Reported {
    let status = Report {
        status: Status::Waiting,
        tool: Some("Bash".into()),
        reason: Some(AttentionReason::Permission),
        since: "2026-12-17T09:05:00Z".parse().unwrap(),
    };
    let details = Details {
        branch: Some("main".into()),
        model: Some("Opus 5.5".into()),
        context: Some(42),
        ..Details::default()
    };
    Reported {
        agent_session_id: Some("5f1c2e0a".into()),
        status: Some(status),
        details: Some(details),
        ..Reported::default()
    }
}

fn conversation() -> Conversation {
    Conversation {
        id: "5f1c2e0a".into(),
        title: "Resize bug".into(),
        prompt: "fix the resize".into(),
        last_prompt: "and the tests".into(),
        changed: AT.parse().unwrap(),
    }
}

#[test]
fn a_running_agent_has_its_report_and_its_conversation_on_the_card() {
    let full = Full::new(
        &info(RunState::Running),
        &project(),
        &reported(),
        Some(&conversation()),
    );
    let expected = json!({
        "id": SESSION, "project": "tablo", "name": "Fix resize", "status": "waiting",
        "tool": "Bash", "reason": "permission", "since": "2026-12-17T09:05:00Z",
        "title": "Resize bug", "branch": "main", "spawned_by": null,
        "project_id": PROJECT, "folder": "/work/tablo", "created_at": AT,
        "model": "Opus 5.5", "context": 42, "first_prompt": "fix the resize",
        "last_prompt": "and the tests", "conversation": "5f1c2e0a",
    });
    assert_eq!(serde_json::to_value(&full).unwrap(), expected);
    assert_eq!(
        serde_json::to_value(&full.card).unwrap()["status"],
        "waiting"
    );
}

#[test]
fn a_stopped_agent_shows_no_old_report_and_an_unknown_conversation_no_title() {
    let full = Full::new(&info(RunState::Stopped), &project(), &reported(), None);
    let card = &full.card;
    assert_eq!(
        (card.status.as_str(), card.tool.as_ref(), card.since),
        ("stopped", None, None)
    );
    assert_eq!((card.title.as_str(), full.first_prompt.as_str()), ("", ""));
    let exited = Full::new(
        &info(RunState::Exited { code: Some(1) }),
        &project(),
        &reported(),
        None,
    );
    assert_eq!(exited.card.status, "exited");
    let fresh = Full::new(
        &info(RunState::Running),
        &project(),
        &Reported::default(),
        None,
    );
    assert_eq!(fresh.card.status, "running");
}

#[test]
fn the_filter_takes_a_project_by_name_or_id_and_a_status() {
    let waiting = Full::new(&info(RunState::Running), &project(), &reported(), None);
    let stopped = Full::new(&info(RunState::Stopped), &project(), &reported(), None);
    let both = || vec![waiting.clone(), stopped.clone()];
    assert_eq!(card::filter(both(), Some("Tablo"), None).len(), 2);
    assert_eq!(
        card::filter(both(), Some(PROJECT), Some("WAITING")),
        std::slice::from_ref(&waiting)
    );
    assert!(card::filter(both(), Some("odyn"), None).is_empty());
    assert_eq!(
        card::filter(both(), None, Some("stopped")),
        std::slice::from_ref(&stopped)
    );
}

#[test]
fn all_gives_a_card_per_agent_with_its_project_and_no_shell() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp"));
    let sleep = || {
        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", "sleep 30"]);
        command
    };
    let size = Size { rows: 24, cols: 80 };
    let agent = registry.create(project.id, sleep(), size, |_| {}, |_| {});
    let shell = registry.create_shell(project.id, sleep(), size, |_| {}, |_| {});
    let (agent, _shell) = (agent.unwrap(), shell.unwrap());

    let cards = card::all(&registry, &Conversations::default(), None);
    let found: Vec<_> = cards
        .iter()
        .map(|full| (full.card.id, &full.card.status))
        .collect();
    assert_eq!(found, [(agent.id, &"running".to_owned())]);
    assert_eq!(cards[0].card.project, project.name);
    registry.stop_all();
}
