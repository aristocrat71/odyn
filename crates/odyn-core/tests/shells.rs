#![cfg(unix)]

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use odyn_core::{CommandBuilder, ProjectId, Registry, SessionInfo, SessionKind, Size};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(10);
const SAYS_ID: &str = "echo id=${ODYN_SESSION_ID:-none}; sleep 300";

fn script(text: &str) -> CommandBuilder {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", text]);
    command
}

/// The output until `text` shows, or the test fails.
fn wait_for(output: &Receiver<Vec<u8>>, text: &str) -> String {
    let deadline = Instant::now() + TIMEOUT;
    let mut seen = String::new();
    while !seen.contains(text) {
        let left = deadline.saturating_duration_since(Instant::now());
        let bytes = output.recv_timeout(left).expect(text);
        seen.push_str(&String::from_utf8_lossy(&bytes));
    }
    seen
}

fn shell(registry: &Registry, project: ProjectId, command: CommandBuilder) -> SessionInfo {
    let created = registry.create_shell(project, command, SIZE, |_| {}, |_| {});
    created.unwrap()
}

fn agent(registry: &Registry, project: ProjectId, command: CommandBuilder) -> SessionInfo {
    registry
        .create(project, command, SIZE, |_| {}, |_| {})
        .unwrap()
}

#[test]
fn a_shell_gets_no_session_variables_and_an_agent_does() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp")).id;
    for kind in [SessionKind::Agent, SessionKind::Shell] {
        let (tx, output) = mpsc::channel();
        let on_output = move |bytes| {
            let _ = tx.send(bytes);
        };
        let command = script(SAYS_ID);
        let info = match kind {
            SessionKind::Agent => registry.create(project, command, SIZE, on_output, |_| {}),
            SessionKind::Shell => registry.create_shell(project, command, SIZE, on_output, |_| {}),
        };
        let info = info.unwrap();
        let wanted = match kind {
            SessionKind::Agent => format!("id={}", info.id),
            SessionKind::Shell => "id=none".into(),
        };
        wait_for(&output, &wanted);
        assert_eq!(registry.info(info.id).unwrap().kind, kind);
    }
}

#[test]
fn shells_are_named_terminals_apart_from_the_agents() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp")).id;
    let first = agent(&registry, project, script("sleep 300"));
    let one = shell(&registry, project, script("sleep 300"));
    let two = shell(&registry, project, script("sleep 300"));
    assert_eq!(first.name, "Untitled");
    assert_eq!([one.name, two.name.clone()], ["Terminal 1", "Terminal 2"]);

    assert!(registry.rename_session(two.id, "terminal 1").is_err());
    assert_eq!(
        registry.rename_session(two.id, "Untitled").unwrap().name,
        "Untitled"
    );
    assert!(
        registry
            .restart(two.id, script("sleep 300"), SIZE, |_| {}, |_| {})
            .is_err()
    );
}
