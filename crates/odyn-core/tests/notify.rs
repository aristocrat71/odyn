use std::fs;
use std::path::PathBuf;

use odyn_core::{Event, EventKind, Notice, NoticeError, Project, Registry, Reported};
use odyn_core::{Saved, SavedSession, SessionId, Store, store};

/// A registry with one stopped session, read from a store file of its own.
struct Fixture {
    folder: PathBuf,
    registry: Registry,
    session: SessionId,
}

fn fixture() -> Fixture {
    let folder = std::env::temp_dir().join(format!("odyn-notify-{}", SessionId::generate()));
    let project = Project {
        id: "019ae8a4-3c00-7000-8000-000000000003".parse().unwrap(),
        name: "odyn".into(),
        folder: "/Users/owner/projects/odyn".into(),
        created_at: "2026-12-04T10:00:00Z".parse().unwrap(),
    };
    let session = SavedSession {
        id: "019ae8a4-3c00-7000-8000-000000000002".parse().unwrap(),
        project: project.id,
        name: "ash".into(),
        folder: project.folder.clone(),
        created_at: "2026-12-04T10:15:00Z".parse().unwrap(),
        claude_session_id: None,
        spawned_by: None,
        choice: Default::default(),
    };
    let saved = Saved {
        version: store::VERSION,
        projects: vec![project],
        sessions: vec![session.clone()],
        models: Default::default(),
    };
    let store = Store::new(folder.join("store.json"));
    store.save(&saved).unwrap();
    Fixture {
        registry: Registry::open(store),
        session: session.id,
        folder,
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn line(file: &str, agent_session_id: Option<&str>) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{file}.json", env!("CARGO_MANIFEST_DIR"));
    let event: Event = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let agent_session_id = agent_session_id.map(String::from);
    let notice = Notice {
        event,
        agent_session_id,
    };
    notice.to_line()
}

#[test]
fn an_event_is_recorded_on_its_session() {
    let fixture = fixture();
    let (registry, id) = (&fixture.registry, fixture.session);
    assert_eq!(registry.reported(id), Some(Reported::default()));

    registry.notify(&line("tool_started", Some("abc"))).unwrap();
    let reported = registry.reported(id).unwrap();
    let kind = reported.last_event.unwrap().kind;
    let name = "Bash".into();
    assert_eq!(kind, EventKind::ToolStarted { name });
    assert_eq!(reported.agent_session_id.as_deref(), Some("abc"));

    // An event without the agent's id keeps the id of an earlier event.
    registry.notify(&line("turn_ended", None)).unwrap();
    let reported = registry.reported(id).unwrap();
    assert_eq!(reported.last_event.unwrap().kind, EventKind::TurnEnded);
    assert_eq!(reported.agent_session_id.as_deref(), Some("abc"));

    registry.notify(&line("session_started", None)).unwrap();
}

#[test]
fn a_message_is_one_line_and_extra_fields_are_ignored() {
    let fixture = fixture();
    let text = String::from_utf8(line("needs_attention", Some("abc"))).unwrap();
    assert!(!text.contains('\n'));
    let more = text.replacen('{', r#"{"v":2,"#, 1);
    fixture.registry.notify(more.as_bytes()).unwrap();
}

#[test]
fn a_broken_message_is_refused_and_changes_nothing() {
    let fixture = fixture();
    let (registry, id) = (&fixture.registry, fixture.session);
    registry.notify(&line("tool_started", Some("abc"))).unwrap();
    let before = registry.reported(id);

    let good = String::from_utf8(line("turn_ended", Some("xyz"))).unwrap();
    let format = |text: &str| match registry.notify(text.as_bytes()) {
        Err(NoticeError::Format(_)) => {}
        other => panic!("{text} gave {other:?}"),
    };
    format("");
    format("{");
    format(&good[..good.len() - 1]);
    format(&good.replace("turn_ended", "turn_exploded"));
    format(&good.replace("2026-12-04T10:15:00Z", "yesterday"));
    format(&good.replace("\"session\"", "\"sesion\""));

    let other = good.replace("0002\"", "0009\"");
    let refused = registry.notify(other.as_bytes());
    assert!(matches!(refused, Err(NoticeError::NoSuchSession(_))));

    let started = String::from_utf8(line("session_started", None)).unwrap();
    let elsewhere = started.replace("0003\"", "0004\"");
    let refused = registry.notify(elsewhere.as_bytes());
    assert_eq!(refused, Err(NoticeError::WrongProject));

    let long = format!("{}{}", good, " ".repeat(odyn_core::notice::MAX_BYTES));
    assert_eq!(registry.notify(long.as_bytes()), Err(NoticeError::TooLarge));

    assert_eq!(registry.reported(id), before);
}
