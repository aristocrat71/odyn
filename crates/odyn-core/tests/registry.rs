#![cfg(unix)]

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use odyn_core::{CommandBuilder, Exit, NameError, ProjectId, Refused, Registry, RunState};
use odyn_core::{SessionId, SessionInfo, Size, Timestamp};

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
    create_in(registry, "/tmp", script)
}

/// Starts a session in the project of `folder`. The project is added when it is new.
fn create_in(registry: &Registry, folder: &str, script: &str) -> Running {
    let project = registry.add_project(Path::new(folder)).id;
    let (out_tx, output) = mpsc::channel();
    let (exit_tx, exit) = mpsc::channel();
    let on_output = move |bytes| {
        let _ = out_tx.send(bytes);
    };
    let on_exit = move |exit| {
        let _ = exit_tx.send(exit);
    };
    let info = registry
        .create(project, shell(script), SIZE, on_output, on_exit)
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

fn name(registry: &Registry, id: SessionId) -> String {
    registry.info(id).unwrap().name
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

#[test]
fn a_session_that_ends_by_itself_stays_listed_with_its_exit_code() {
    let registry = Registry::default();
    let other = create(&registry, WAITS);
    let ended = create(&registry, "echo ready; exit 3");

    assert_eq!(
        ended.exit.recv_timeout(TIMEOUT).unwrap(),
        Exit { code: Some(3) }
    );
    let state = RunState::Exited { code: Some(3) };
    assert_eq!(registry.info(ended.id).unwrap().state, state);
    assert_eq!(registry.info(other.id).unwrap().state, RunState::Running);
    assert_eq!(ids(&registry), [other.id, ended.id]);
}

#[test]
fn an_ended_session_restarts_with_the_same_id_and_a_running_one_does_not() {
    let registry = Registry::default();
    let ended = create(&registry, "echo ready; exit 0");
    ended.exit.recv_timeout(TIMEOUT).unwrap();
    let created = registry.info(ended.id).unwrap();

    let (tx, output) = mpsc::channel();
    let on_output = move |bytes| {
        let _ = tx.send(bytes);
    };
    let again = registry.restart(ended.id, shell(WAITS), SIZE, on_output, |_| {});
    let again = again.unwrap();
    assert_eq!(again.id, ended.id);
    assert_eq!(again.created_at, created.created_at);
    assert_eq!(again.state, RunState::Running);
    assert_eq!(registry.list(), [again]);
    assert!(output.recv_timeout(TIMEOUT).is_ok());

    let busy = registry.restart(ended.id, shell(WAITS), SIZE, |_| {}, |_| {});
    assert!(busy.is_err());
    let unknown = SessionId::generate();
    assert!(
        registry
            .restart(unknown, shell(WAITS), SIZE, |_| {}, |_| {})
            .is_err()
    );
}

#[test]
fn stopping_all_sessions_stops_every_program_and_keeps_the_list() {
    let registry = Registry::default();
    let sessions = [create(&registry, WAITS), create(&registry, WAITS)];
    let pids = sessions.each_ref().map(|running| running.pid(&registry));
    let before = registry.list();

    registry.stop_all();
    pids.into_iter().for_each(wait_until_gone);
    let after = registry.list();
    assert!(after.iter().all(|info| info.state == RunState::Stopped));
    let same = |(a, b): (&SessionInfo, &SessionInfo)| a.id == b.id && a.name == b.name;
    assert!(before.len() == after.len() && before.iter().zip(&after).all(same));
    assert!(registry.get(sessions[0].id).is_none());
}

#[test]
fn a_stopped_session_starts_again_and_the_old_exit_does_not_end_it() {
    let registry = Registry::default();
    let first = create(&registry, WAITS);
    // The stopped program's exit is reported after the lock is free: start again at once.
    registry.stop_all();
    let again = registry.restart(first.id, shell(WAITS), SIZE, |_| {}, |_| {});
    assert_eq!(again.unwrap().state, RunState::Running);

    first.exit.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(registry.info(first.id).unwrap().state, RunState::Running);
    assert_eq!(name(&registry, first.id), "Untitled");
}

#[test]
fn dropping_the_registry_stops_every_program() {
    let registry = Registry::default();
    let running = create(&registry, WAITS);
    let pid = running.pid(&registry);

    drop(registry);
    wait_until_gone(pid);
}

#[test]
fn sessions_get_tree_names_that_are_unique_in_their_project() {
    let registry = Registry::default();
    let first = create_in(&registry, "/tmp", WAITS);
    let second = create_in(&registry, "/tmp", WAITS);
    let elsewhere = create_in(&registry, "/usr", WAITS);

    // The second session would be "Untitled" too, so it gets a number.
    assert_eq!(name(&registry, first.id), "Untitled");
    assert_eq!(name(&registry, second.id), "Untitled 2");
    assert_eq!(name(&registry, elsewhere.id), "Untitled");
    let infos = registry.list();
    assert_eq!(infos[0].project, infos[1].project);
    assert_ne!(infos[0].project, infos[2].project);
    assert_eq!(infos[2].folder, Path::new("/usr"));

    // A closed session frees its name.
    registry.close(first.id);
    let third = create_in(&registry, "/tmp", WAITS);
    assert_eq!(name(&registry, third.id), "Untitled");
}

#[test]
fn sessions_that_start_at_the_same_moment_get_different_names() {
    let registry = Registry::default();
    registry.add_project(Path::new("/tmp"));
    thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| create(&registry, WAITS));
        }
    });
    let mut names: Vec<String> = registry.list().into_iter().map(|info| info.name).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Untitled",
            "Untitled 2",
            "Untitled 3",
            "Untitled 4",
            "Untitled 5",
            "Untitled 6"
        ]
    );
}

#[test]
fn a_session_is_renamed_unless_its_project_has_the_name() {
    let registry = Registry::default();
    let first = create_in(&registry, "/tmp", WAITS);
    let second = create_in(&registry, "/tmp", WAITS);
    let elsewhere = create_in(&registry, "/usr", WAITS);

    let renamed = registry.rename_session(first.id, "  Api server ").unwrap();
    assert_eq!(renamed.name, "Api server");
    assert_eq!(registry.info(first.id), Some(renamed));
    let taken = Refused::Name(NameError::Taken("API SERVER".into()));
    assert_eq!(registry.rename_session(second.id, "API SERVER"), Err(taken));
    let bad = Refused::Name(NameError::Forbidden('/'));
    assert_eq!(registry.rename_session(second.id, "a/b"), Err(bad));
    assert_eq!(name(&registry, second.id), "Untitled 2");

    // Its own name in another case, and a name of another project, are free.
    assert!(registry.rename_session(first.id, "API server").is_ok());
    assert!(registry.rename_session(elsewhere.id, "api server").is_ok());
    // A new session does not take a name that the owner gave.
    registry.rename_session(second.id, "Untitled").unwrap();
    let third = create_in(&registry, "/tmp", WAITS);
    assert_eq!(name(&registry, third.id), "Untitled 2");
    let unknown = registry.rename_session(SessionId::generate(), "x");
    assert_eq!(unknown, Err(Refused::NoSuchSession));
}

#[test]
fn a_session_does_not_start_in_a_project_that_does_not_exist() {
    let registry = Registry::default();
    let unknown = ProjectId::generate();
    let refused = registry.create(unknown, shell(WAITS), SIZE, |_| {}, |_| {});
    assert_eq!(refused.unwrap_err().kind(), std::io::ErrorKind::NotFound);
    assert!(registry.list().is_empty());
}

#[test]
fn a_project_with_sessions_is_removed_only_when_its_sessions_may_close() {
    let registry = Registry::default();
    let first = create_in(&registry, "/tmp", WAITS);
    let ended = create_in(&registry, "/tmp", "echo ready; exit 0");
    ended.exit.recv_timeout(TIMEOUT).unwrap();
    let mut other = create_in(&registry, "/usr", WAITS);
    let project = registry.info(first.id).unwrap().project;
    let pid = first.pid(&registry);

    // A stopped session counts too: it is still in the list.
    let refused = registry.remove_project(project, false);
    assert_eq!(refused, Err(Refused::HasSessions(2)));
    assert_eq!(registry.projects().len(), 2);
    assert!(alive(pid));

    let removed = registry.remove_project(project, true).unwrap();
    assert_eq!(removed.folder, Path::new("/tmp"));
    wait_until_gone(pid);
    assert_eq!(ids(&registry), [other.id]);
    assert_eq!(registry.projects().len(), 1);
    registry.get(other.id).unwrap().write(b"x\n").unwrap();
    other.wait_for("got-x");
    let again = registry.remove_project(project, true);
    assert_eq!(again, Err(Refused::NoSuchProject));
}

#[test]
fn a_project_with_no_sessions_is_removed_at_once() {
    let registry = Registry::default();
    let running = create_in(&registry, "/tmp", WAITS);
    let project = registry.info(running.id).unwrap().project;
    registry.close(running.id);

    assert!(registry.remove_project(project, false).is_ok());
    assert!(registry.projects().is_empty());
}
