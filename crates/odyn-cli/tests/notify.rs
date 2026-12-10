#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use odyn_core::socket::Listener;
use odyn_core::{CommandBuilder, EventKind, Registry, Reported, SessionId, Size};

const STOP: &str = r#"{"session_id":"5f1c2e0a","cwd":"/tmp","hook_event_name":"Stop"}"#;
/// "Well under a second", with room for a busy test machine.
const FAST: Duration = Duration::from_millis(700);

/// A folder of its own for one test, with a short name: a socket path is at most 104 bytes.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let id = SessionId::generate().to_string();
        let folder = std::env::temp_dir().join(format!("odyn-{}", &id[24..]));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("run/odyn.sock")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An app without a window: a registry with one running session, and the listener.
struct App {
    registry: Arc<Registry>,
    session: SessionId,
    _listener: Listener,
}

fn app(folder: &Folder) -> App {
    let registry = Arc::new(Registry::default());
    let project = registry.add_project(Path::new("/tmp")).id;
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "sleep 300"]);
    let size = Size { rows: 24, cols: 80 };
    let info = registry.create(project, command, size, |_| {}, |_| {});
    let core = registry.clone();
    let listener = Listener::bind(&folder.socket(), move |message| {
        core.notify(message).map_err(|error| error.to_string())
    });
    App {
        registry,
        session: info.unwrap().id,
        _listener: listener.unwrap(),
    }
}

/// The program, started once before: macOS checks a new program file at its first
/// start, and that takes some hundred milliseconds one time.
fn program() -> Command {
    static WARM: Once = Once::new();
    let program = env!("CARGO_BIN_EXE_odyn-cli");
    WARM.call_once(|| {
        let mut first = Command::new(program);
        let _ = first.arg("notify").stdin(Stdio::null()).status();
    });
    Command::new(program)
}

/// Runs the real program as a hook does, and checks what every hook must keep:
/// exit code 0, no output, and an end in well under a second.
fn notify(session: Option<&str>, socket: &Path, input: &str) {
    let mut command = program();
    command.arg("notify").env("ODYN_SOCKET", socket);
    command
        .env_remove("ODYN_SESSION_ID")
        .env_remove("ODYN_PROJECT_ID");
    if let Some(session) = session {
        command.env("ODYN_SESSION_ID", session);
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let mut child = command.spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let Output {
        status,
        stdout,
        stderr,
    } = child.wait_with_output().unwrap();
    let took = start.elapsed();
    assert_eq!(status.code(), Some(0));
    assert_eq!((stdout, stderr), (Vec::new(), Vec::new()));
    assert!(took < FAST, "odyn notify took {took:?}");
    println!("odyn notify took {took:?}");
}

#[test]
fn a_hook_changes_what_the_registry_knows_of_its_session() {
    let folder = Folder::new();
    let app = app(&folder);
    let id = app.session.to_string();
    assert_eq!(
        app.registry.reported(app.session),
        Some(Reported::default())
    );

    let tool = r#"{"session_id":"5f1c2e0a","hook_event_name":"PreToolUse","tool_name":"Bash",
        "tool_input":{"command":"ls"}}"#;
    notify(Some(&id), &folder.socket(), tool);
    let reported = app.registry.reported(app.session).unwrap();
    let name = "Bash".into();
    assert_eq!(
        reported.last_event.unwrap().kind,
        EventKind::ToolStarted { name }
    );
    assert_eq!(reported.agent_session_id.as_deref(), Some("5f1c2e0a"));

    notify(Some(&id), &folder.socket(), STOP);
    let reported = app.registry.reported(app.session).unwrap();
    let event = reported.last_event.unwrap();
    assert_eq!(
        (event.session, event.kind),
        (app.session, EventKind::TurnEnded)
    );
}

#[test]
fn a_hook_that_cannot_report_is_silent_and_changes_nothing() {
    let folder = Folder::new();
    let app = app(&folder);
    let id = app.session.to_string();
    let other = SessionId::generate().to_string();

    notify(None, &folder.socket(), STOP);
    notify(Some("not-an-id"), &folder.socket(), STOP);
    notify(Some(&other), &folder.socket(), STOP);
    notify(Some(&id), &folder.socket(), "");
    notify(Some(&id), &folder.socket(), "{\"hook_event_name\":");
    notify(
        Some(&id),
        &folder.socket(),
        r#"{"hook_event_name":"FromTheFuture"}"#,
    );
    // A start without the project variable is not an event of the schema.
    let start = r#"{"hook_event_name":"SessionStart","cwd":"/tmp"}"#;
    notify(Some(&id), &folder.socket(), start);
    assert_eq!(
        app.registry.reported(app.session),
        Some(Reported::default())
    );
}

#[test]
fn with_no_app_a_hook_ends_at_once_and_prints_nothing() {
    let folder = Folder::new();
    let id = SessionId::generate().to_string();
    notify(Some(&id), &folder.socket(), STOP);

    // The socket file of an app that was killed: the connection is refused.
    fs::create_dir_all(folder.socket().parent().unwrap()).unwrap();
    drop(UnixListener::bind(folder.socket()).unwrap());
    notify(Some(&id), &folder.socket(), STOP);
}

#[test]
fn an_app_that_does_not_answer_holds_a_hook_for_less_than_a_second() {
    let folder = Folder::new();
    fs::create_dir_all(folder.socket().parent().unwrap()).unwrap();
    let _deaf = UnixListener::bind(folder.socket()).unwrap();
    let id = SessionId::generate().to_string();
    notify(Some(&id), &folder.socket(), STOP);
}

#[test]
fn a_hook_whose_input_never_ends_gives_up() {
    let folder = Folder::new();
    let mut command = program();
    command.arg("notify").env("ODYN_SOCKET", folder.socket());
    command.env("ODYN_SESSION_ID", SessionId::generate().to_string());
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let mut child = command.spawn().unwrap();
    let _open = child.stdin.take().unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(0));
    assert!(start.elapsed() < FAST);
}

/// The whole way of a status: a program that the registry starts runs the hook command
/// of the settings file, with only the variables that Odyn gave it.
#[test]
fn a_program_of_odyn_reports_its_status_with_the_hook_command() {
    use odyn_core::hooks;
    use odyn_core::status::Status;
    use std::sync::mpsc;

    let folder = Folder::new();
    let registry = Arc::new(Registry::default());
    let core = registry.clone();
    let _listener = Listener::bind(&folder.socket(), move |message| {
        core.notify(message).map_err(|error| error.to_string())
    });
    let (heard, changes) = mpsc::channel();
    registry.watch_status(move |_, report| {
        let _ = heard.send(report.map(|report| (report.status, report.tool.clone())));
    });

    let hook = hooks::command(Path::new(env!("CARGO_BIN_EXE_odyn-cli")));
    let events = [
        r#""hook_event_name":"SessionStart","source":"startup""#,
        r#""hook_event_name":"UserPromptSubmit","prompt":"a secret""#,
        r#""hook_event_name":"PreToolUse","tool_name":"Bash""#,
        r#""hook_event_name":"PermissionRequest","tool_name":"Bash""#,
        r#""hook_event_name":"PostToolUse","tool_name":"Bash""#,
        r#""hook_event_name":"Stop""#,
    ];
    let line = |event: &&str| {
        format!("printf '%s' '{{\"session_id\":\"5f1c\",\"cwd\":\"/tmp\",{event}}}' | {hook}\n")
    };
    let script: String = events.iter().map(line).collect();
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", &script]);
    command.env("ODYN_SOCKET", folder.socket());
    let project = registry.add_project(Path::new("/tmp")).id;
    let size = Size { rows: 24, cols: 80 };
    let info = registry.create(project, command, size, |_| {}, |_| {});
    let id = info.unwrap().id;

    let bash = || Some("Bash".to_string());
    let want = [
        (Status::Started, None),
        (Status::Working, None),
        (Status::Working, bash()),
        (Status::Waiting, bash()),
        (Status::Working, None),
        (Status::Done, None),
        // The program ends with no `SessionEnd` hook.
        (Status::Ended, None),
    ];
    for want in want {
        let heard = changes.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(heard, Some(want));
    }
    let reported = registry.reported(id).unwrap();
    assert_eq!(reported.agent_session_id.as_deref(), Some("5f1c"));
}
