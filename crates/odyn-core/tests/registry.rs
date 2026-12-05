#![cfg(unix)]

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use odyn_core::{CommandBuilder, Exit, Registry, RunState, SessionId, Size, Timestamp};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(10);
const WAITS: &str = "echo ready; read line; echo got-$line; sleep 300";

/// One session of a registry that runs a shell script.
struct Running {
    id: SessionId,
    output: Receiver<Vec<u8>>,
    exit: Receiver<Exit>,
    seen: String,
}

fn shell(script: &str) -> CommandBuilder {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", script]);
    command
}

fn create(registry: &Registry, script: &str) -> Running {
    let (out_tx, output) = mpsc::channel();
    let (exit_tx, exit) = mpsc::channel();
    let on_output = move |bytes| {
        let _ = out_tx.send(bytes);
    };
    let on_exit = move |exit| {
        let _ = exit_tx.send(exit);
    };
    let info = registry
        .create(Path::new("/tmp"), shell(script), SIZE, on_output, on_exit)
        .unwrap();
    let seen = String::new();
    let mut running = Running {
        id: info.id,
        output,
        exit,
        seen,
    };
    running.wait_for("ready");
    running
}

impl Running {
    fn wait_for(&mut self, text: &str) {
        let deadline = Instant::now() + TIMEOUT;
        while !self.seen.contains(text) {
            let left = deadline.saturating_duration_since(Instant::now());
            let bytes = self.output.recv_timeout(left).expect(text);
            self.seen.push_str(&String::from_utf8_lossy(&bytes));
        }
    }

    fn pid(&self, registry: &Registry) -> u32 {
        registry.get(self.id).unwrap().pid().unwrap()
    }
}

fn alive(pid: u32) -> bool {
    let mut probe = std::process::Command::new("kill");
    probe.args(["-0", &pid.to_string()]);
    probe.stderr(std::process::Stdio::null());
    probe.status().unwrap().success()
}

fn wait_until_gone(pid: u32) {
    let deadline = Instant::now() + TIMEOUT;
    while alive(pid) {
        assert!(Instant::now() < deadline, "process {pid} is still running");
        thread::sleep(Duration::from_millis(50));
    }
}

fn ids(registry: &Registry) -> Vec<SessionId> {
    registry.list().iter().map(|info| info.id).collect()
}

#[test]
fn created_sessions_are_listed_oldest_first_with_folder_time_and_state() {
    let registry = Registry::default();
    let before = Timestamp::now();
    let first = create(&registry, WAITS);
    let second = create(&registry, WAITS);

    let list = registry.list();
    assert_eq!(ids(&registry), [first.id, second.id]);
    for info in &list {
        assert_eq!(info.folder, Path::new("/tmp"));
        assert_eq!(info.state, RunState::Running);
        assert!(before <= info.created_at && info.created_at <= Timestamp::now());
    }
    assert_eq!(registry.info(second.id).as_ref(), Some(&list[1]));
    assert_ne!(first.pid(&registry), second.pid(&registry));
}

#[test]
fn each_session_has_its_own_pty() {
    let registry = Registry::default();
    let mut first = create(&registry, WAITS);
    let mut second = create(&registry, WAITS);

    registry.get(second.id).unwrap().write(b"two\n").unwrap();
    second.wait_for("got-two");
    registry.get(first.id).unwrap().write(b"one\n").unwrap();
    first.wait_for("got-one");
    assert!(!first.seen.contains("two"));
    assert!(!second.seen.contains("one"));
}

#[test]
fn closing_a_session_stops_its_program_and_removes_it() {
    let registry = Registry::default();
    let running = create(&registry, WAITS);
    let pid = running.pid(&registry);

    assert!(registry.close(running.id));
    assert_eq!(
        running.exit.recv_timeout(TIMEOUT).unwrap(),
        Exit { code: None }
    );
    wait_until_gone(pid);
    assert!(registry.list().is_empty());
    assert!(registry.get(running.id).is_none());
    assert!(!registry.close(running.id));
}

#[test]
fn closing_one_session_leaves_the_others_running() {
    let registry = Registry::default();
    let mut first = create(&registry, WAITS);
    let second = create(&registry, WAITS);
    let mut third = create(&registry, WAITS);
    let closed = second.pid(&registry);

    assert!(registry.close(second.id));
    wait_until_gone(closed);
    assert_eq!(ids(&registry), [first.id, third.id]);
    for running in [&mut first, &mut third] {
        assert!(alive(running.pid(&registry)));
        registry.get(running.id).unwrap().write(b"x\n").unwrap();
        running.wait_for("got-x");
        assert_eq!(registry.info(running.id).unwrap().state, RunState::Running);
        assert!(running.exit.try_recv().is_err());
    }
}
