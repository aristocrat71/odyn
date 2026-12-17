#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};

use odyn_core::SessionId;
use odyn_core::hooks;
use odyn_core::master::{self, Master};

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
    assert!(
        text.contains("`'/Applications/My Odyn.app/odyn-cli' agent list"),
        "{text}"
    );
}

#[test]
fn install_writes_the_files_and_the_launch_uses_them_without_the_subagent_tool() {
    let data = folder();
    let cli = data.0.join("odyn-cli");
    assert!(Master::install(&data.0, &cli, None).is_err());
    fs::write(&cli, "").unwrap();
    let master = Master::install(&data.0, &cli, None).unwrap();
    assert!(master.folder.is_dir());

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
