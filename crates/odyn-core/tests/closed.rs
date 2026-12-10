#![cfg(unix)]

use std::fs;
use std::path::PathBuf;

use odyn_core::registry::MAX_CLOSED;
use odyn_core::{CommandBuilder, Event, EventId, EventKind, Notice, Registry, RunState};
use odyn_core::{SessionId, SessionInfo, Size, Store, Timestamp};

const SIZE: Size = Size { rows: 24, cols: 80 };

/// A store file in a folder of its own. The folder is removed at the end of the test.
struct File(PathBuf);

impl File {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("odyn-closed-{}", SessionId::generate()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder.join("store.json"))
    }

    fn open(&self) -> Registry {
        Registry::open(Store::new(&self.0))
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

/// A new session in the project of `folder`. With `conversation`, a hook has reported that id.
fn start(registry: &Registry, folder: &str, conversation: Option<&str>) -> SessionInfo {
    let project = registry.add_project(folder.as_ref()).id;
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "sleep 300"]);
    let created = registry.create(project, command, SIZE, |_| {}, |_| {});
    let session = created.unwrap();
    let event = Event {
        id: EventId::generate(),
        session: session.id,
        at: Timestamp::now(),
        kind: EventKind::TurnEnded,
    };
    let notice = Notice {
        event,
        agent_session_id: conversation.map(String::from),
    };
    registry.notify(&notice.to_line()).unwrap();
    registry.info(session.id).unwrap()
}

fn closed_names(registry: &Registry) -> Vec<String> {
    let closed = registry.closed();
    closed.into_iter().map(|closed| closed.name).collect()
}

#[test]
fn a_closed_session_with_a_conversation_is_kept_and_one_without_is_not() {
    let file = File::new();
    let registry = file.open();
    let ash = start(&registry, "/tmp", Some("5f1c"));
    let birch = start(&registry, "/tmp", None);
    let cedar = start(&registry, "/tmp", Some("0b7d"));
    for id in [ash.id, birch.id, cedar.id] {
        assert!(registry.close(id));
    }
    assert!(registry.list().is_empty());
    assert_eq!(closed_names(&registry), ["Untitled 3", "Untitled"]);
    assert_eq!(registry.closed()[1].id, ash.id);

    // A closed session keeps its name. The name of the session without a conversation is free.
    assert_eq!(start(&registry, "/tmp", None).name, "Untitled 2");
    let elm = start(&registry, "/tmp", None);
    assert_eq!(elm.name, "Untitled 4");
    assert!(registry.rename_session(elm.id, "Untitled").is_err());
    // After a restart of the app, the closed sessions are still there, and nothing runs.
    assert_eq!(file.open().closed(), registry.closed());
}

#[test]
fn a_reopened_session_is_listed_again_stopped_with_its_conversation() {
    let file = File::new();
    let registry = file.open();
    let ash = start(&registry, "/tmp", Some("5f1c"));
    start(&registry, "/tmp", None);
    registry.close(ash.id);
    drop(registry);

    let registry = file.open();
    let back = registry.reopen(ash.id).unwrap();
    assert_eq!((back.state, back.resumable), (RunState::Stopped, true));
    assert_eq!((back.id, back.name.as_str()), (ash.id, "Untitled"));
    assert_eq!(back.created_at, ash.created_at);
    let conversation = registry.reported(ash.id).unwrap().agent_session_id;
    assert_eq!(conversation.as_deref(), Some("5f1c"));
    assert!(registry.closed().is_empty() && registry.reopen(ash.id).is_none());
    // It is the newest of the list now, and the file says the same.
    assert_eq!(registry.list().last(), Some(&back));
    let again = file.open();
    assert_eq!(again.list().last(), Some(&back));
    assert!(again.closed().is_empty());
}

#[test]
fn only_the_newest_closed_sessions_are_kept_and_a_removed_project_takes_its_own() {
    let file = File::new();
    let registry = file.open();
    let other = start(&registry, "/usr", Some("0b7d"));
    registry.close(other.id);
    let mut names = Vec::new();
    for _ in 0..MAX_CLOSED {
        let session = start(&registry, "/tmp", Some("5f1c"));
        registry.close(session.id);
        names.insert(0, session.name);
    }
    // The oldest one, of the other project, fell off the end.
    assert_eq!(closed_names(&registry), names);
    assert_eq!(registry.closed().len(), MAX_CLOSED);

    // A project with only closed sessions has no sessions to confirm.
    let project = registry.closed()[0].project;
    registry.remove_project(project, false).unwrap();
    assert!(registry.closed().is_empty() && file.open().closed().is_empty());
}
