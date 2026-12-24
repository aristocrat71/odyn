#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};

use odyn_core::choice::Choice;
use odyn_core::hooks;
use odyn_core::master::{self, Master};
use odyn_core::models::Models;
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

fn launched(master: &Master, conversation: Option<&str>) -> String {
    script(&master.launch(conversation, &Choice::default()).unwrap())
}

fn script(command: &CommandBuilder) -> String {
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
    let file = Path::new("/Users/ada/Library/Application Support/odyn/master-instructions.md");
    let settings = master::settings(cli, file, None);
    let rule = "Bash('/Applications/My Odyn.app/odyn-cli' agent *)";
    let read = format!("Read(/{})", file.display());
    assert_eq!(
        settings["permissions"]["allow"],
        serde_json::json!([rule, read])
    );
    assert_eq!(settings["hooks"], hooks::settings(cli, None)["hooks"]);
    let text = master::instructions(cli, &Models::default());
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
    assert!(Master::install(&data.0, work.clone(), &cli, None, &Models::default()).is_err());
    fs::write(&cli, "").unwrap();
    let master = Master::install(&data.0, work.clone(), &cli, None, &Models::default()).unwrap();
    assert_eq!(master.folder, work);

    let started = launched(&master, None);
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
    let resumed = launched(&master, Some("5f1c"));
    assert!(
        resumed.ends_with(&format!("exec claude --resume 5f1c {args}")),
        "{resumed}"
    );
    assert!(
        master
            .launch(Some("--version"), &Choice::default())
            .is_err()
    );
    let written = fs::read_to_string(data.0.join("master-instructions.md")).unwrap();
    assert!(written.contains("master agent"));
}

#[test]
fn the_launch_names_the_version_of_the_instructions_and_a_change_gives_a_notice() {
    let data = folder();
    let cli = data.0.join("odyn-cli");
    fs::write(&cli, "").unwrap();
    let master = Master::install(&data.0, data.0.clone(), &cli, None, &Models::default()).unwrap();
    let file = data.0.join("master-instructions.md");
    let command = master.launch(None, &Choice::default()).unwrap();
    let env = |name| {
        command
            .get_env(name)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!(env(master::INSTRUCTIONS_ENV), file.to_string_lossy());
    let started = env(master::VERSION_ENV);
    assert_eq!(
        started,
        master::version(&master::instructions(&cli, &Models::default()))
    );
    assert_eq!(master::changed(&file, &started), None);

    fs::write(&file, "- `odyn-cli agent new --project P --task T`").unwrap();
    let notice = master::changed(&file, &started).unwrap();
    assert!(notice.contains(&file.display().to_string()), "{notice}");
    let now = master::version("- `odyn-cli agent new --project P --task T`");
    assert!(notice.contains(&now), "{notice}");
    assert_ne!(now, started);

    Master::install(&data.0, data.0.clone(), &cli, None, &Models::default()).unwrap();
    assert_eq!(master::changed(&file, &started), None);
    fs::remove_file(&file).unwrap();
    assert_eq!(master::changed(&file, &started), None);
    assert!(master.launch(None, &Choice::default()).is_err());
}

#[test]
fn each_session_gets_the_notice_once_for_each_version() {
    let data = folder();
    let file = data.0.join("master-instructions.md");
    fs::write(&file, "first").unwrap();
    let started = master::version("first");
    let (one, two) = (SessionId::generate(), SessionId::generate());
    assert_eq!(master::changed_once(&file, &started, one), None);

    fs::write(&file, "second").unwrap();
    let notice = master::changed_once(&file, &started, one).unwrap();
    assert!(notice.contains(&master::version("second")), "{notice}");
    assert_eq!(master::changed_once(&file, &started, one), None);
    assert!(master::changed_once(&file, &started, two).is_some());
    assert_eq!(master::changed_once(&file, &started, two), None);

    fs::write(&file, "third").unwrap();
    let notice = master::changed_once(&file, &started, one).unwrap();
    assert!(notice.contains(&master::version("third")), "{notice}");
    assert_eq!(master::changed_once(&file, &started, one), None);

    // A state file that is gone, or that cannot be read, gives the notice again.
    let state = data.0.join(format!("master-notice-{one}"));
    fs::remove_file(&state).unwrap();
    assert!(master::changed_once(&file, &started, one).is_some());
    fs::remove_file(&state).unwrap();
    fs::create_dir(&state).unwrap();
    assert!(master::changed_once(&file, &started, one).is_some());
    assert!(master::changed_once(&file, &started, one).is_some());

    fs::write(&file, "first").unwrap();
    assert_eq!(master::changed_once(&file, &started, two), None);
    fs::remove_file(&file).unwrap();
    assert_eq!(master::changed_once(&file, &started, two), None);
}

#[test]
fn a_fresh_master_has_a_new_conversation_the_handoff_first_and_the_version() {
    let data = folder();
    let cli = data.0.join("odyn-cli");
    fs::write(&cli, "").unwrap();
    let master = Master::install(&data.0, data.0.clone(), &cli, None, &Models::default()).unwrap();
    let file = data.0.join("master-instructions.md");
    let version = master::version(&fs::read_to_string(&file).unwrap());

    let first = odyn_core::handoff::first_prompt("ash: on fix-login, waits for review");
    let command = master.fresh(Some(&first), &Choice::default()).unwrap();
    let started = script(&command);
    assert!(!started.contains("--resume"), "{started}");
    assert!(
        started.ends_with("--disallowedTools Agent -- 'This is a new master session. The master before you left this handoff. Check it with `list` before you act on it, then wait for the owner.\n\nash: on fix-login, waits for review'"),
        "{started}"
    );
    let env = command.get_env(master::VERSION_ENV).unwrap();
    assert_eq!(env.to_string_lossy(), version);
    assert!(
        script(&master.fresh(None, &Choice::default()).unwrap())
            .ends_with("--disallowedTools Agent")
    );

    let asked = master.handoff_request();
    assert!(
        asked.contains(&format!("'{}' agent handoff", cli.display())),
        "{asked}"
    );
}

#[test]
fn the_version_is_fixed_for_a_text_and_tells_texts_apart() {
    assert_eq!(master::version(""), "cbf29ce484222325");
    assert_eq!(master::version("a"), "af63dc4c8601ec8c");
    assert_ne!(master::version("--model"), master::version("--modem"));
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

#[test]
fn the_rule_for_new_names_each_kind_of_task_with_the_owners_pick() {
    let cli = Path::new("/Applications/Odyn.app/odyn-cli");
    let models = Models {
        analysis: odyn_core::models::Pick {
            model: "sonnet".into(),
            effort: "medium".into(),
        },
        ..Models::default()
    };
    let text = master::instructions(cli, &models);
    for line in [
        "- Quick analysis tasks, such as lookups, \"where is X\" and \"what does Y do\": `--model haiku --effort medium`.",
        "- Major analysis and small code changes, such as routine code changes, explaining a flow over several files, reviewing a change, a contained fix or a small feature on a known branch: `--model sonnet --effort medium`.",
        "- Major code changes, such as harder building, fixing and refactoring over several files: `--model opus --effort high`.",
        "- Critical code changes, such as hard bugs, wide changes and design work: `--model opus --effort high`.",
    ] {
        assert!(text.lines().any(|have| have == line), "{line}\n{text}");
    }
    assert!(!text.contains("Pick the smallest model"), "{text}");
    assert!(text.contains("Use `fable` only for very extensive research across many sources"));
    // The list of efforts names them, and no fixed text asks for them.
    assert_eq!(text.matches("xhigh").count(), 1, "{text}");
    assert_eq!(text.matches("`max`").count(), 1, "{text}");
    assert_ne!(text, master::instructions(cli, &Models::default()));
}

#[test]
fn the_master_starts_with_its_own_model_and_new_rules_reach_it_as_a_notice() {
    let data = folder();
    let cli = data.0.join("odyn-cli");
    fs::write(&cli, "").unwrap();
    let master = Master::install(&data.0, data.0.clone(), &cli, None, &Models::default()).unwrap();
    let own = Models::default().master.choice();
    let command = master.launch(None, &own).unwrap();
    let started = script(&command);
    assert!(
        started.ends_with("--disallowedTools Agent --model opus --effort medium"),
        "{started}"
    );
    let resumed = launched_with(&master, Some("5f1c"), &own);
    assert!(resumed.contains("--resume 5f1c"), "{resumed}");
    assert!(
        resumed.ends_with("--model opus --effort medium"),
        "{resumed}"
    );

    let version = command
        .get_env(master::VERSION_ENV)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let file = data.0.join("master-instructions.md");
    assert_eq!(master::changed(&file, &version), None);
    let mut models = Models::default();
    models.quick.model = "sonnet".into();
    master.write_instructions(&models).unwrap();
    assert!(master::changed(&file, &version).is_some());
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("`--model sonnet --effort medium`")
    );
}

fn launched_with(master: &Master, conversation: Option<&str>, choice: &Choice) -> String {
    script(&master.launch(conversation, choice).unwrap())
}
