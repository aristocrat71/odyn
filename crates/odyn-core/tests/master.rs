#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};

use odyn_core::hooks;
use odyn_core::master::{self, Master};
use odyn_core::{CommandBuilder, Refused, Registry, SessionId, Size, Store};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn folder() -> Folder {
    let name = format!("odyn master {}", SessionId::generate());
    let folder = std::env::temp_dir().join(name);
    fs::create_dir_all(&folder).unwrap();
    Folder(folder)
}

fn script(master: &Master, conversation: Option<&str>) -> String {
    let command = master.launch(conversation).unwrap();
    command
        .get_argv()
        .last()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn the_master_may_run_odyn_cli_agent_and_has_odyns_hooks() {
    let cli = Path::new("/Applications/My Odyn.app/odyn-cli");
    let settings = master::settings(cli, None);
    let rule = "Bash('/Applications/My Odyn.app/odyn-cli' agent *)";
    assert_eq!(settings["permissions"]["allow"], serde_json::json!([rule]));
    assert_eq!(settings["hooks"], hooks::settings(cli, None)["hooks"]);
    let text = master::instructions(cli);
    for model in odyn_core::choice::MODELS {
        assert!(text.contains(&format!("`{model}`")), "{model}");
    }
    assert!(
        text.contains("`'/Applications/My Odyn.app/odyn-cli' agent list"),
        "{text}"
    );
}

#[test]
fn install_writes_the_files_and_the_launch_uses_them_without_the_subagent_tool() {
    let data = folder();
    let cli = data.0.join("odyn-cli");
    let work = data.0.join("work");
    fs::create_dir(&work).unwrap();
    assert!(Master::install(&data.0, work.clone(), &cli, None).is_err());
    fs::write(&cli, "").unwrap();
    let master = Master::install(&data.0, work.clone(), &cli, None).unwrap();
    assert_eq!(master.folder, work);

    let started = script(&master, None);
    let quoted = |name: &str| format!("'{}'", data.0.join(name).display());
    let settings = quoted("master-settings.json");
    let instructions = quoted("master-instructions.md");
    let args = format!(
        "--settings {settings} --append-system-prompt-file {instructions} --disallowedTools Agent"
    );
    assert!(
        started.ends_with(&format!("exec claude {args}")),
        "{started}"
    );
    let resumed = script(&master, Some("5f1c"));
    assert!(
        resumed.ends_with(&format!("exec claude --resume 5f1c {args}")),
        "{resumed}"
    );
    assert!(master.launch(Some("--version")).is_err());
    let written = fs::read_to_string(data.0.join("master-instructions.md")).unwrap();
    assert!(written.contains("master agent"));
}

#[test]
fn the_master_works_in_the_projects_folder_if_there_is_one() {
    let home = folder();
    assert_eq!(master::folder(&home.0), home.0);
    fs::create_dir(home.0.join("Projects")).unwrap();
    assert_eq!(master::folder(&home.0), home.0.join("Projects"));
}

#[test]
fn the_master_project_comes_first_keeps_its_name_and_holds_one_agent() {
    let data = folder();
    let registry = Registry::open(Store::new(data.0.join("store.json")));
    let tablo = registry.add_project(Path::new("/tmp"));
    let master = registry.pin_master(&data.0);
    assert_eq!(master.name, "Master");
    assert_eq!(registry.projects()[0].id, master.id);
    assert_eq!(
        registry.rename_project(master.id, "Boss"),
        Err(Refused::Pinned)
    );
    assert_eq!(
        registry.remove_project(master.id, true),
        Err(Refused::Pinned)
    );

    let agent = registry.master().unwrap();
    let orchestrator = registry.info(agent).unwrap();
    assert_eq!(orchestrator.name, "Orchestrator");
    assert_eq!(
        registry.rename_session(agent, "Boss"),
        Err(Refused::Orchestrator)
    );
    assert!(!registry.close(agent));
    assert_eq!(registry.may_add_agent(master.id), Err(Refused::OneMaster));
    let size = Size { rows: 24, cols: 80 };
    let command = CommandBuilder::new("/usr/bin/true");
    assert!(
        registry
            .create(master.id, command, size, |_| {}, |_| {})
            .is_err()
    );
    assert!(registry.may_add_agent(tablo.id).is_ok());

    let again = Registry::open(Store::new(data.0.join("store.json")));
    assert_eq!(again.pin_master(&data.0).id, master.id);
    assert_eq!(again.projects().len(), 2);
    assert_eq!(again.master(), Some(agent));
}
