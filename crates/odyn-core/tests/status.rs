#![cfg(unix)]

//! The status of a session in the registry: from hooks, from keys, and from the exit.

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use odyn_core::status::{Report, Status};
use odyn_core::{AttentionReason, CommandBuilder, Event, EventId, EventKind, Notice, Registry};
use odyn_core::{NoticeError, SessionId, Size, Timestamp};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(10);
/// Prints the ids that the registry sets, then runs until it gets a line.
const SCRIPT: &str = "echo ids $ODYN_SESSION_ID $ODYN_PROJECT_ID.; read line";

type Change = (SessionId, Option<Report>);

struct Fixture {
    registry: Registry,
    id: SessionId,
    changes: Receiver<Change>,
    output: Receiver<Vec<u8>>,
}

fn shell() -> CommandBuilder {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", SCRIPT]);
    command
}

fn output() -> (impl FnMut(Vec<u8>) + Send + 'static, Receiver<Vec<u8>>) {
    let (tx, rx) = mpsc::channel();
    let send = move |bytes| {
        let _ = tx.send(bytes);
    };
    (send, rx)
}

fn fixture() -> Fixture {
    let registry = Registry::default();
    let (tx, changes) = mpsc::channel();
    registry.watch_status(move |id, report| {
        let _ = tx.send((id, report.cloned()));
    });
    let project = registry.add_project(Path::new("/tmp")).id;
    let (on_output, output) = output();
    let info = registry.create(project, shell(), SIZE, on_output, |_| {});
    let id = info.unwrap().id;
    Fixture {
        registry,
        id,
        changes,
        output,
    }
}

impl Fixture {
    fn hook(&self, kind: EventKind) {
        let event = Event {
            id: EventId::generate(),
            session: self.id,
            at: Timestamp::now(),
            kind,
        };
        let notice = Notice {
            event,
            agent_session_id: Some("abc".into()),
        };
        self.registry.notify(&notice.to_line()).unwrap();
    }

    /// The next change that the watcher heard: the status and the tool.
    fn heard(&self) -> Option<(Status, Option<String>)> {
        let (id, report) = self.changes.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(id, self.id);
        report.map(|report| (report.status, report.tool))
    }

    fn end_program(&self) {
        self.registry.get(self.id).unwrap().write(b"go\n").unwrap();
    }
}

fn permission() -> EventKind {
    let reason = AttentionReason::Permission;
    EventKind::NeedsAttention { reason }
}

fn tool_started() -> EventKind {
    let name = "Bash".into();
    EventKind::ToolStarted { name }
}

#[test]
fn hooks_and_keys_change_the_status_and_the_watcher_hears_each_change() {
    let fixture = fixture();
    let bash = || Some("Bash".to_string());
    assert_eq!(fixture.registry.reported(fixture.id).unwrap().status, None);

    fixture.hook(tool_started());
    assert_eq!(fixture.heard(), Some((Status::Working, bash())));
    fixture.hook(permission());
    assert_eq!(fixture.heard(), Some((Status::Waiting, bash())));
    // The late second report of the same prompt is no change.
    fixture.hook(permission());
    fixture.registry.keys_sent(fixture.id, b"\x1b[B");
    fixture.registry.keys_sent(fixture.id, b"\r");
    assert_eq!(fixture.heard(), Some((Status::Working, bash())));
    fixture.hook(EventKind::TurnEnded);
    assert_eq!(fixture.heard(), Some((Status::Done, None)));
    let kept = fixture
        .registry
        .reported(fixture.id)
        .unwrap()
        .status
        .unwrap();
    assert_eq!(kept.status, Status::Done);

    fixture.hook(tool_started());
    fixture.hook(permission());
    fixture.registry.keys_sent(fixture.id, b"\x1b");
    let heard: Vec<_> = (0..3).map(|_| fixture.heard().unwrap().0).collect();
    assert_eq!(heard, [Status::Working, Status::Waiting, Status::Started]);
    assert!(fixture.changes.try_recv().is_err());
}

#[test]
fn the_program_gets_the_ids_of_its_session_and_its_project() {
    let fixture = fixture();
    let info = fixture.registry.info(fixture.id).unwrap();
    let want = format!("ids {} {}.", info.id, info.project);
    let mut seen = String::new();
    while !seen.contains(&want) {
        let bytes = fixture.output.recv_timeout(TIMEOUT).expect(&seen);
        seen.push_str(&String::from_utf8_lossy(&bytes));
    }
}

#[test]
fn an_exit_with_no_session_end_gives_ended_and_a_restart_clears_it() {
    let fixture = fixture();
    let (registry, id) = (&fixture.registry, fixture.id);
    fixture.hook(tool_started());
    assert_eq!(fixture.heard().unwrap().0, Status::Working);
    fixture.end_program();
    assert_eq!(fixture.heard(), Some((Status::Ended, None)));

    // A hook that arrives after the end is recorded, and gives no status.
    fixture.hook(tool_started());
    assert!(registry.reported(id).unwrap().last_event.is_some());
    assert_eq!(
        registry.reported(id).unwrap().status.unwrap().status,
        Status::Ended
    );

    let (on_output, _output) = output();
    registry
        .restart(id, shell(), SIZE, on_output, |_| {})
        .unwrap();
    assert_eq!(fixture.heard(), None);
    // Only the conversation of the earlier program is still known, for Resume.
    let reported = registry.reported(id).unwrap();
    assert_eq!(reported.agent_session_id.as_deref(), Some("abc"));
    assert_eq!((reported.last_event, reported.status), (None, None));

    // A program with no hooks at all still ends as "ended".
    fixture.end_program();
    assert_eq!(fixture.heard(), Some((Status::Ended, None)));
    registry.stop_all();
    assert_eq!(registry.reported(id).unwrap().status, None);
}

/// The details of the status line: kept with the folder inside the project, and told once.
#[test]
fn the_details_of_a_running_session_are_kept_and_cleared_by_a_restart() {
    use odyn_core::Details;
    use odyn_core::details::Update;

    let mut fixture = fixture();
    let (tx, heard) = mpsc::channel();
    fixture.registry.watch_details(move |id, details| {
        let _ = tx.send((id, details.cloned()));
    });
    let details = |folder: &str, context| Details {
        folder: Some(folder.into()),
        branch: Some("main".into()),
        model: Some("Opus 5.5".into()),
        context,
        ..Details::default()
    };
    let send = |details: Details, session| {
        let line = Update { session, details }.to_line();
        fixture.registry.notify(&line)
    };
    let known = |fixture: &Fixture| fixture.registry.reported(fixture.id).unwrap().details;

    send(details("/tmp/src/app", None), fixture.id).unwrap();
    let inside = Some(details("src/app", None));
    assert_eq!(
        heard.recv_timeout(TIMEOUT).unwrap(),
        (fixture.id, inside.clone())
    );
    assert_eq!(known(&fixture), inside);
    // The same details again are not news. A folder outside the project keeps its path.
    send(details("/tmp/src/app", None), fixture.id).unwrap();
    send(details("/var/log", Some(41)), fixture.id).unwrap();
    let outside = Some(details("/var/log", Some(41)));
    assert_eq!(
        heard.recv_timeout(TIMEOUT).unwrap(),
        (fixture.id, outside.clone())
    );
    let other = send(details("/tmp", None), SessionId::generate());
    assert!(matches!(other, Err(NoticeError::NoSuchSession(_))));
    let broken = format!(
        r#"{{"session":"{}","details":{{"context":"full"}}}}"#,
        fixture.id
    );
    let refused = fixture.registry.notify(broken.as_bytes());
    assert!(matches!(refused, Err(NoticeError::Format(_))));
    // The details do not touch the status, and the status does not touch them.
    fixture.hook(tool_started());
    assert_eq!(known(&fixture), outside);

    // An ended program keeps its details, and takes no new ones. A new program starts clean.
    fixture
        .registry
        .get(fixture.id)
        .unwrap()
        .write(b"\n")
        .unwrap();
    while fixture.heard() != Some((Status::Ended, None)) {}
    send(details("/tmp", Some(50)), fixture.id).unwrap();
    assert_eq!(known(&fixture), outside);
    let (on_output, output) = output();
    let restarted = fixture
        .registry
        .restart(fixture.id, shell(), SIZE, on_output, |_| {});
    restarted.unwrap();
    fixture.output = output;
    assert_eq!(heard.recv_timeout(TIMEOUT).unwrap(), (fixture.id, None));
    assert_eq!(known(&fixture), None);
}
