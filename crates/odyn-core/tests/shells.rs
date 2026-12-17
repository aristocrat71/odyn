#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use odyn_core::{CommandBuilder, ProjectId, Registry, SessionId, SessionInfo};
use odyn_core::{SessionKind, Size, Store};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(10);
const SAYS_ID: &str = "echo id=${ODYN_SESSION_ID:-none}; sleep 300";

/// A folder of its own, removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = format!("odyn-shells-{}", SessionId::generate());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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

#[test]
fn shells_are_never_saved_and_stopping_all_removes_them() {
    let folder = Folder::new();
    let store = folder.0.join("store.json");
    let registry = Registry::open(Store::new(&store));
    let project = registry.add_project(Path::new("/tmp")).id;
    let kept = agent(&registry, project, script("sleep 300"));
    let gone = shell(&registry, project, script("sleep 300"));
    let saved = fs::read_to_string(&store).unwrap();
    assert!(saved.contains(&kept.id.to_string()) && !saved.contains(&gone.id.to_string()));

    registry.stop_all();
    let ids: Vec<SessionId> = registry.list().iter().map(|info| info.id).collect();
    assert_eq!(ids, [kept.id]);
    drop(registry);
    let again = Registry::open(Store::new(&store));
    assert_eq!(again.list().len(), 1);
}

#[test]
fn a_project_with_only_shells_is_removed_and_its_shells_stop() {
    let registry = Registry::default();
    let project = registry.add_project(Path::new("/tmp")).id;
    let info = shell(&registry, project, script("sleep 300"));
    let pid = registry.get(info.id).unwrap().pid().unwrap();

    assert!(registry.remove_project(project, false).is_ok());
    assert!(registry.list().is_empty());
    let alive = || {
        let mut probe = std::process::Command::new("kill");
        probe
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null());
        probe.status().unwrap().success()
    };
    let deadline = Instant::now() + TIMEOUT;
    while alive() {
        assert!(Instant::now() < deadline, "process {pid} is still running");
        std::thread::sleep(Duration::from_millis(20));
    }
}
