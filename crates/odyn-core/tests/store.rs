use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use odyn_core::StoreError;
use odyn_core::choice::Choice;
use odyn_core::{Project, Registry, Saved, SavedSession, SessionId, Store};
use odyn_core::{StoreProblem, store};

/// A folder of its own for one test. It is removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("odyn-store-{}", SessionId::generate()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn store(&self) -> Store {
        Store::new(self.0.join("store.json"))
    }

    fn files(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.0).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample() -> Saved {
    let project = Project {
        id: "019ae8a4-3c00-7000-8000-000000000003".parse().unwrap(),
        name: "odyn".into(),
        folder: "/Users/owner/projects/odyn".into(),
        created_at: "2026-12-04T10:00:00Z".parse().unwrap(),
    };
    let session = |id: &str, name: &str, claude: Option<&str>| SavedSession {
        id: id.parse().unwrap(),
        project: project.id,
        name: name.into(),
        folder: project.folder.clone(),
        created_at: "2026-12-04T10:15:00Z".parse().unwrap(),
        claude_session_id: claude.map(String::from),
        spawned_by: None,
        choice: Choice::default(),
    };
    let sessions = vec![
        session("019ae8a4-3c00-7000-8000-000000000002", "ash", None),
        session(
            "019ae8a4-3c00-7000-8000-000000000004",
            "birch",
            Some("5f1c"),
        ),
    ];
    Saved {
        version: store::VERSION,
        projects: vec![project],
        sessions,
        models: Default::default(),
    }
}

#[test]
fn what_is_saved_is_what_is_loaded() {
    let folder = Folder::new();
    let store = folder.store();
    store.save(&sample()).unwrap();
    assert_eq!(store.load().unwrap(), Some(sample()));

    let mut changed = sample();
    changed.sessions.remove(0);
    store.save(&changed).unwrap();
    assert_eq!(store.load().unwrap(), Some(changed));
}

#[test]
fn the_file_is_readable_text_with_a_version_and_utc_times() {
    let folder = Folder::new();
    folder.store().save(&sample()).unwrap();
    let text = fs::read_to_string(folder.store().path()).unwrap();
    assert!(text.starts_with("{\n  \"version\": 5,\n  \"projects\": [\n"));
    assert!(text.contains("\"created_at\": \"2026-12-04T10:15:00Z\""));
    assert!(text.contains("\"claude_session_id\": null"));
    assert!(text.ends_with("}\n"));
}

#[test]
fn a_missing_file_is_an_empty_start_and_saving_makes_its_folder() {
    let folder = Folder::new();
    let store = Store::new(folder.0.join("data").join("store.json"));
    assert!(store.load().unwrap().is_none());
    store.save(&sample()).unwrap();
    assert_eq!(store.load().unwrap(), Some(sample()));
}

#[test]
fn saving_leaves_no_temporary_file_behind() {
    let folder = Folder::new();
    for _ in 0..3 {
        folder.store().save(&sample()).unwrap();
    }
    assert_eq!(folder.files(), ["store.json"]);
}

#[test]
fn a_save_that_fails_keeps_the_old_file_and_leaves_no_temporary_file() {
    let folder = Folder::new();
    // A folder with the store's name: the rename onto it fails.
    fs::create_dir_all(folder.store().path().join("inner")).unwrap();
    assert!(folder.store().save(&sample()).is_err());
    assert_eq!(folder.files(), ["store.json"]);
    assert!(folder.store().path().join("inner").is_dir());
}

/// Writes `text` as the store file, and gives the error of loading it.
fn broken(folder: &Folder, text: &str) -> StoreError {
    fs::write(folder.store().path(), text).unwrap();
    let error = folder.store().load().unwrap_err();
    // Loading never changes the file.
    assert_eq!(fs::read_to_string(folder.store().path()).unwrap(), text);
    assert_eq!(folder.files(), ["store.json"]);
    error
}

fn text_of(change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut json = serde_json::to_value(sample()).unwrap();
    change(&mut json);
    serde_json::to_string_pretty(&json).unwrap()
}

#[test]
fn a_broken_file_gives_an_error_and_keeps_its_bytes() {
    let folder = Folder::new();
    let cut = &text_of(|_| {})[..40];
    assert!(matches!(broken(&folder, cut), StoreError::Format(_)));
    assert!(matches!(broken(&folder, ""), StoreError::Format(_)));

    let newer = text_of(|json| json["version"] = 6.into());
    let error = broken(&folder, &newer);
    assert!(matches!(error, StoreError::Version(6)));
    assert!(error.to_string().contains("format version 6"));

    let no_name = text_of(|json| drop(json["projects"][0].as_object_mut().unwrap().remove("name")));
    let error = broken(&folder, &no_name);
    assert!(
        error.to_string().contains("missing field `name`"),
        "{error}"
    );

    let no_version = text_of(|json| drop(json.as_object_mut().unwrap().remove("version")));
    assert!(matches!(
        broken(&folder, &no_version),
        StoreError::Format(_)
    ));

    let extra = text_of(|json| json["sessions"][0]["colour"] = "red".into());
    assert!(matches!(broken(&folder, &extra), StoreError::Format(_)));

    let lost = text_of(|json| json["projects"] = serde_json::json!([]));
    assert!(matches!(broken(&folder, &lost), StoreError::NoProject(name) if name == "ash"));

    // Version 3 and later have no closed sessions.
    let closed = text_of(|json| json["closed"] = serde_json::json!([]));
    assert!(matches!(broken(&folder, &closed), StoreError::Format(_)));
}

/// A file as version 1 of the format wrote it.
const VERSION_1: &str = r#"{
  "version": 1,
  "projects": [
    {
      "id": "019ae8a4-3c00-7000-8000-000000000003",
      "name": "odyn",
      "folder": "/Users/owner/projects/odyn",
      "created_at": "2026-12-04T10:00:00Z"
    }
  ],
  "sessions": [
    {
      "id": "019ae8a4-3c00-7000-8000-000000000002",
      "project": "019ae8a4-3c00-7000-8000-000000000003",
      "name": "ash",
      "folder": "/Users/owner/projects/odyn",
      "created_at": "2026-12-04T10:15:00Z",
      "claude_session_id": null
    },
    {
      "id": "019ae8a4-3c00-7000-8000-000000000004",
      "project": "019ae8a4-3c00-7000-8000-000000000003",
      "name": "birch",
      "folder": "/Users/owner/projects/odyn",
      "created_at": "2026-12-04T10:15:00Z",
      "claude_session_id": "5f1c"
    }
  ]
}
"#;

#[test]
fn a_file_of_version_1_or_2_loads_and_is_saved_as_version_5() {
    let folder = Folder::new();
    let store = folder.store();
    fs::write(store.path(), VERSION_1).unwrap();
    let mut want = sample();
    assert_eq!(store.load().unwrap(), Some(want.clone()));
    // Loading does not change the file. The registry writes the new format at its next change.
    assert_eq!(fs::read_to_string(store.path()).unwrap(), VERSION_1);

    let registry = Registry::open(folder.store());
    assert!(registry.store_problem().is_none());
    let ash = want.sessions[0].id;
    registry.rename_session(ash, "reviewer").unwrap();
    want.sessions[0].name = "reviewer".into();
    assert_eq!(store.load().unwrap(), Some(want));
    assert!(
        fs::read_to_string(store.path())
            .unwrap()
            .starts_with("{\n  \"version\": 5,")
    );

    // Version 2 also kept closed sessions. They are dropped.
    let closed = r#""closed": [{ "session": {}, "closed_at": "2026-12-04T11:30:00Z" }],"#;
    let version_2 = VERSION_1
        .replace("\"version\": 1", "\"version\": 2")
        .replace("\"sessions\"", &format!("{closed}\n  \"sessions\""));
    fs::write(store.path(), version_2).unwrap();
    assert_eq!(store.load().unwrap().unwrap().sessions, sample().sessions);
}

#[test]
fn a_file_set_aside_keeps_its_bytes_under_a_new_name() {
    let folder = Folder::new();
    let store = folder.store();
    fs::write(store.path(), "not json").unwrap();
    let aside = store.set_aside().unwrap();

    assert_eq!(fs::read_to_string(&aside).unwrap(), "not json");
    let name = aside.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with("store.json.broken-20") && name.ends_with('Z'));
    assert_eq!(folder.files(), [name]);
    assert!(store.load().unwrap().is_none());
    // The same second again: the first file is not replaced.
    fs::write(store.path(), "second").unwrap();
    if let Ok(other) = store.set_aside() {
        assert_ne!(other, aside);
    }
    assert_eq!(fs::read_to_string(Path::new(&aside)).unwrap(), "not json");
}

fn problems(registry: &Registry) -> Receiver<Option<StoreProblem>> {
    let (tx, seen) = mpsc::channel();
    registry.watch_store(move |problem| {
        let _ = tx.send(problem.cloned());
    });
    seen
}

#[test]
fn a_registry_never_writes_over_a_file_it_cannot_read() {
    let folder = Folder::new();
    let path = folder.store().path().to_path_buf();
    fs::write(&path, "{ \"version\": 1, \"projects\": [").unwrap();
    let registry = Registry::open(folder.store());
    let seen = problems(&registry);

    let problem = registry.store_problem().unwrap();
    assert!(problem.unreadable);
    assert!(problem.sentence.contains(path.to_str().unwrap()));
    assert!(registry.projects().is_empty());
    let added = registry.add_project(Path::new("/code/odyn"));
    registry.rename_project(added.id, "Odyn").unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{ \"version\": 1, \"projects\": ["
    );
    assert_eq!(folder.files(), ["store.json"]);
    assert!(seen.try_recv().is_err());

    let aside = registry.set_store_aside().unwrap();
    assert_eq!(
        fs::read_to_string(&aside).unwrap(),
        "{ \"version\": 1, \"projects\": ["
    );
    assert_eq!(seen.try_recv().unwrap(), None);
    assert!(registry.store_problem().is_none());
    // What the owner did in the meantime is in the new file.
    assert_eq!(
        Registry::open(folder.store()).projects(),
        registry.projects()
    );
    assert!(registry.set_store_aside().is_err());
    assert_eq!(folder.files().len(), 2);
}

#[test]
fn a_save_that_fails_is_reported_and_the_next_one_is_tried_again() {
    let folder = Folder::new();
    let registry = Registry::open(folder.store());
    let seen = problems(&registry);
    registry.add_project(Path::new("/code/odyn"));
    assert!(seen.try_recv().is_err());

    let saved = fs::read(folder.store().path()).unwrap();
    fs::remove_file(folder.store().path()).unwrap();
    fs::create_dir_all(folder.store().path().join("inner")).unwrap();
    registry.add_project(Path::new("/code/tablo"));
    let problem = seen.try_recv().unwrap().unwrap();
    assert!(!problem.unreadable && problem.sentence.contains("could not save"));
    assert_eq!(registry.store_problem(), Some(problem));
    assert_eq!(registry.projects().len(), 2);
    assert!(registry.set_store_aside().is_err());

    fs::remove_dir_all(folder.store().path()).unwrap();
    registry.add_project(Path::new("/code/third"));
    assert_eq!(seen.try_recv().unwrap(), None);
    assert_eq!(
        Registry::open(folder.store()).projects(),
        registry.projects()
    );
    assert_ne!(fs::read(folder.store().path()).unwrap(), saved);
}

#[test]
fn a_file_of_version_3_loads_and_is_saved_as_version_5() {
    let folder = Folder::new();
    let store = folder.store();
    let version_3 = VERSION_1.replace("\"version\": 1", "\"version\": 3");
    fs::write(store.path(), &version_3).unwrap();
    assert_eq!(store.load().unwrap(), Some(sample()));

    let registry = Registry::open(folder.store());
    registry
        .rename_session(sample().sessions[0].id, "reviewer")
        .unwrap();
    let text = fs::read_to_string(store.path()).unwrap();
    assert!(text.starts_with("{\n  \"version\": 5,"));
    assert_eq!(text.matches("\"spawned_by\": null").count(), 2);
}

#[cfg(unix)]
#[test]
fn a_child_keeps_its_master_its_model_and_its_effort_after_a_restart() {
    let folder = Folder::new();
    let registry = Registry::open(folder.store());
    let project = registry.add_project(Path::new("/tmp")).id;
    let master = SessionId::generate();
    let command = odyn_core::CommandBuilder::new("/usr/bin/true");
    let size = odyn_core::Size { rows: 24, cols: 80 };
    let choice = Choice::checked(Some("sonnet"), Some("high")).unwrap();
    let child = registry.create_child(
        project,
        master,
        choice.clone(),
        command,
        size,
        |_| {},
        |_| {},
    );
    let child = child.unwrap();
    assert_eq!((child.spawned_by, &child.choice), (Some(master), &choice));
    registry.stop_all();

    let again = Registry::open(folder.store()).info(child.id).unwrap();
    assert_eq!((again.spawned_by, again.choice), (Some(master), choice));
}
