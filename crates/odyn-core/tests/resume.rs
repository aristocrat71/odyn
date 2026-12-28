#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;

use odyn_core::{CommandBuilder, Event, EventId, EventKind, Exit, Notice, Registry, RunState};
use odyn_core::{SessionId, SessionInfo, Size, Store, Timestamp, launch, steer};

const SIZE: Size = Size { rows: 24, cols: 80 };
const FIRST: &str = "5f1c2e0a-93b7-4d6e-8a1f-0c2d3e4f5a6b";
const SECOND: &str = "0b7d4c1e-2a3f-4b5c-9d8e-7f6a5b4c3d2e";

/// A store file in a folder of its own. The folder is removed at the end of the test.
struct File(PathBuf);

impl File {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("odyn-resume-{}", SessionId::generate()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder.join("store.json"))
    }

    fn open(&self) -> Registry {
        Registry::open(Store::new(&self.0))
    }

    fn text(&self) -> String {
        fs::read_to_string(&self.0).unwrap()
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn sleeps() -> CommandBuilder {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "sleep 300"]);
    command
}

fn start(registry: &Registry) -> SessionInfo {
    let project = registry.add_project("/tmp".as_ref()).id;
    let created = registry.create(project, sleeps(), SIZE, |_| {}, |_| {});
    created.unwrap()
}

/// One hook of the session's agent, with the id of its conversation.
fn hook(registry: &Registry, session: SessionId, kind: EventKind, conversation: Option<&str>) {
    let event = Event {
        id: EventId::generate(),
        session,
        at: Timestamp::now(),
        kind,
    };
    let notice = Notice {
        event,
        agent_session_id: conversation.map(String::from),
    };
    registry.notify(&notice.to_line()).unwrap();
}

fn conversation(registry: &Registry, id: SessionId) -> Option<String> {
    registry.reported(id).unwrap().agent_session_id
}

#[test]
fn the_conversation_is_saved_and_survives_each_kind_of_restart() {
    let file = File::new();
    let registry = file.open();
    let ash = start(&registry);
    assert!(!ash.resumable && file.text().contains(r#""claude_session_id": null"#));

    hook(&registry, ash.id, EventKind::TurnEnded, Some(FIRST));
    assert!(registry.info(ash.id).unwrap().resumable);
    let wanted = format!(r#""claude_session_id": "{FIRST}""#);
    assert!(file.text().contains(&wanted), "{}", file.text());

    // A reload of the page stops every program. A new program in the session keeps the id.
    registry.stop_all();
    assert_eq!(conversation(&registry, ash.id).as_deref(), Some(FIRST));
    let again = registry.restart(ash.id, sleeps(), SIZE, |_| {}, |_| {});
    assert!(again.unwrap().resumable);
    assert_eq!(conversation(&registry, ash.id).as_deref(), Some(FIRST));
    drop(registry);

    // A restart of the app.
    let registry = file.open();
    let saved = registry.info(ash.id).unwrap();
    assert_eq!((saved.state, saved.resumable), (RunState::Stopped, true));
    assert_eq!(conversation(&registry, ash.id).as_deref(), Some(FIRST));
    let reported = registry.reported(ash.id).unwrap();
    assert_eq!((reported.status, reported.last_event), (None, None));
}

#[test]
fn a_closed_agent_keeps_its_name_and_conversation_and_starts_again() {
    let file = File::new();
    let registry = file.open();
    let ash = start(&registry);
    hook(&registry, ash.id, EventKind::TurnEnded, Some(FIRST));
    registry.rename_session(ash.id, "reviewer").unwrap();

    steer::close(&registry, None, None, ash.id, false).unwrap();
    let closed = registry.info(ash.id).unwrap();
    assert_eq!((closed.state, closed.resumable), (RunState::Stopped, true));
    assert_eq!(registry.reported(ash.id).unwrap().status, None);
    // The same after a restart of the app.
    let again = file.open();
    assert_eq!(again.list(), [closed]);
    for registry in [registry, again] {
        let resumed = registry.restart(ash.id, sleeps(), SIZE, |_| {}, |_| {});
        let resumed = resumed.unwrap();
        assert_eq!(resumed.state, RunState::Running);
        assert_eq!((resumed.id, resumed.name.as_str()), (ash.id, "reviewer"));
        assert_eq!(conversation(&registry, ash.id).as_deref(), Some(FIRST));
    }
}

#[test]
fn the_newest_conversation_wins_and_other_text_is_not_kept() {
    let file = File::new();
    let registry = file.open();
    let ash = start(&registry);
    let (told, hears) = mpsc::channel();
    registry.watch_resumable(move |id, resumable| told.send((id, resumable)).unwrap());

    hook(&registry, ash.id, EventKind::TurnEnded, Some(FIRST));
    let saved = file.text();
    // The same id again, no id, and text that is not an id: nothing changes, nothing is saved.
    for other in [
        Some(FIRST),
        None,
        Some("$(id)"),
        Some("--version"),
        Some(""),
    ] {
        hook(&registry, ash.id, EventKind::TurnEnded, other);
        assert_eq!(conversation(&registry, ash.id).as_deref(), Some(FIRST));
    }
    assert_eq!(file.text(), saved);

    // A cleared conversation reports a new id, in any hook.
    hook(&registry, ash.id, EventKind::AttentionCleared, Some(SECOND));
    assert_eq!(conversation(&registry, ash.id).as_deref(), Some(SECOND));
    assert!(file.text().contains(SECOND) && !file.text().contains(FIRST));
    assert_eq!(conversation(&file.open(), ash.id).as_deref(), Some(SECOND));
    // The watcher hears only the first id: the session was not resumable before it.
    assert_eq!(hears.try_iter().collect::<Vec<_>>(), [(ash.id, true)]);
}

#[test]
fn the_file_holds_nothing_else_that_a_hook_reports() {
    let file = File::new();
    let registry = file.open();
    let ash = start(&registry);
    let before = file.text();
    let name = "SecretTool".to_string();
    hook(
        &registry,
        ash.id,
        EventKind::ToolStarted { name },
        Some(FIRST),
    );
    let reason = "secret-reason".to_string();
    hook(&registry, ash.id, EventKind::SessionEnded { reason }, None);

    let null = r#""claude_session_id": null"#;
    let wanted = before.replace(null, &format!(r#""claude_session_id": "{FIRST}""#));
    assert_eq!(file.text(), wanted);
}

/// Starts a program in the stopped session that ends with code 1, as Claude Code does when
/// it refuses a conversation. `hook` runs while the program waits. Gives "the resume failed".
fn resume_ends_with_an_error(registry: &Registry, id: SessionId, hook: impl FnOnce()) -> bool {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "read line; exit 1"]);
    let (ended, exit) = mpsc::channel::<Exit>();
    let on_exit = move |exit| ended.send(exit).unwrap();
    let started = registry.restart(id, command, SIZE, |_| {}, on_exit);
    started.unwrap();
    hook();
    registry.get(id).unwrap().write(b"\n").unwrap();
    let exit = exit.recv().unwrap();
    let heard = launch::heard(registry.reported(id).unwrap().last_event.as_ref());
    launch::resume_failed(exit, heard)
}

#[test]
fn a_resume_failed_only_when_no_hook_of_the_new_program_ran() {
    let file = File::new();
    let registry = file.open();
    let ash = start(&registry);
    // The hook of the earlier program does not count for the next one.
    hook(&registry, ash.id, EventKind::TurnEnded, Some(FIRST));
    registry.stop_all();

    assert!(resume_ends_with_an_error(&registry, ash.id, || {}));
    // The conversation stays known: the owner can try again, or start a new one.
    assert_eq!(conversation(&registry, ash.id).as_deref(), Some(FIRST));
    // Claude Code runs the SessionEnd hook even when it refuses the conversation.
    let refused = || hook(&registry, ash.id, ended(), Some(FIRST));
    assert!(resume_ends_with_an_error(&registry, ash.id, refused));
    let turn = || hook(&registry, ash.id, EventKind::TurnEnded, Some(FIRST));
    assert!(!resume_ends_with_an_error(&registry, ash.id, turn));
}

fn ended() -> EventKind {
    EventKind::SessionEnded {
        reason: "other".into(),
    }
}
