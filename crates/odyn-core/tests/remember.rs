#![cfg(unix)]

use std::fs;
use std::path::PathBuf;

use odyn_core::{CommandBuilder, Registry, RunState, SessionId, SessionInfo, Size, Store};

const SIZE: Size = Size { rows: 24, cols: 80 };

/// A store file in a folder of its own. The folder is removed at the end of the test.
struct File(PathBuf);

impl File {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("odyn-remember-{}", SessionId::generate()));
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

fn start(registry: &Registry, folder: &str) -> SessionInfo {
    let project = registry.add_project(folder.as_ref()).id;
    let created = registry.create(project, sleeps(), SIZE, |_| {}, |_| {});
    created.unwrap()
}

/// The sessions as they are after a restart of the app: the same, and stopped.
fn stopped(mut sessions: Vec<SessionInfo>) -> Vec<SessionInfo> {
    for info in &mut sessions {
        info.state = RunState::Stopped;
    }
    sessions
}

#[test]
fn projects_and_sessions_are_there_after_a_restart_and_the_sessions_are_stopped() {
    let file = File::new();
    let registry = file.open();
    assert!(registry.projects().is_empty() && registry.store_problem().is_none());
    let ash = start(&registry, "/tmp");
    start(&registry, "/tmp");
    let other = start(&registry, "/usr");
    registry.rename_session(ash.id, "reviewer").unwrap();
    registry.rename_project(other.project, "system").unwrap();
    let (projects, sessions) = (registry.projects(), registry.list());
    drop(registry);

    let again = file.open();
    assert!(again.store_problem().is_none());
    assert_eq!(again.projects(), projects);
    assert_eq!(again.list(), stopped(sessions));
    assert!(again.get(ash.id).is_none());
    // A stopped session keeps its name: the next one in the project gets another.
    assert_eq!(start(&again, "/tmp").name, "Untitled");
    assert_eq!(start(&again, "/tmp").name, "Untitled 3");
}

#[test]
fn a_saved_session_starts_on_request_with_its_id_name_and_folder() {
    let file = File::new();
    let saved = start(&file.open(), "/tmp");

    let registry = file.open();
    let before = file.text();
    let started = registry.restart(saved.id, sleeps(), SIZE, |_| {}, |_| {});
    assert_eq!(started.unwrap(), saved);
    assert!(registry.get(saved.id).unwrap().pid().is_some());
    assert_eq!(file.text(), before);
}

#[test]
fn closed_sessions_and_removed_projects_leave_the_file() {
    let file = File::new();
    let registry = file.open();
    let (ash, birch) = (start(&registry, "/tmp"), start(&registry, "/tmp"));
    let other = start(&registry, "/usr");

    assert!(registry.close(ash.id));
    assert_eq!(
        file.open().list(),
        stopped(vec![birch.clone(), other.clone()])
    );
    registry.remove_project(other.project, true).unwrap();
    let again = file.open();
    assert_eq!(again.list(), stopped(vec![birch]));
    assert_eq!(again.projects(), registry.projects());
}

#[test]
fn stopping_every_program_does_not_change_the_file() {
    let file = File::new();
    let registry = file.open();
    let sessions = vec![start(&registry, "/tmp"), start(&registry, "/tmp")];
    let before = file.text();

    registry.stop_all();
    assert_eq!(file.text(), before);
    drop(registry);
    assert_eq!(file.text(), before);
    assert_eq!(file.open().list(), stopped(sessions));
}
