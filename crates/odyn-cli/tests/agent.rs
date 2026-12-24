#![cfg(unix)]

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

use odyn_core::SessionId;
use odyn_core::control::{self, Answer, Ask, Request};
use odyn_core::master;
use odyn_core::notice::SESSION_ENV;
use odyn_core::socket::{ADDRESS_ENV, Listener, control_address};
use serde_json::{Value, json};

/// A folder of its own for one test, with a short name: a socket path is at most 104 bytes.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let id = SessionId::generate().to_string();
        Self(std::env::temp_dir().join(format!("odyn-{}", &id[24..])))
    }

    fn status(&self) -> PathBuf {
        self.0.join("run/odyn.sock")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn agent(folder: &Folder, caller: Option<&str>, args: &[&str]) -> (Value, Output) {
    agent_with(folder, caller, args, &[])
}

fn agent_with(
    folder: &Folder,
    caller: Option<&str>,
    args: &[&str],
    master: &[(&str, &str)],
) -> (Value, Output) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_odyn-cli"));
    command
        .arg("agent")
        .args(args)
        .env(ADDRESS_ENV, folder.status())
        .env_remove(master::INSTRUCTIONS_ENV)
        .env_remove(master::VERSION_ENV)
        .envs(master.iter().copied());
    match caller {
        Some(caller) => command.env(SESSION_ENV, caller),
        None => command.env_remove(SESSION_ENV),
    };
    let output = command.output().unwrap();
    let line: Value = serde_json::from_slice(&output.stdout).unwrap();
    (line, output)
}

#[test]
fn ping_prints_the_answer_and_names_its_caller() {
    let folder = Folder::new();
    let seen = Arc::new(Mutex::new(Vec::<Request>::new()));
    let keep = seen.clone();
    let _listener = Listener::bind_control(&control_address(&folder.status()), move |line| {
        control::serve(line, |request| {
            keep.lock().unwrap().push(request);
            Answer::Data(json!("pong"))
        })
    })
    .unwrap();
    let caller = SessionId::generate();

    let (line, output) = agent(&folder, Some(&caller.to_string()), &["ping"]);
    assert_eq!(line, json!({ "data": "pong" }));
    assert!(output.status.success());
    let (_, output) = agent(&folder, None, &["ping"]);
    assert!(output.status.success());
    let expected = [Some(caller), None].map(|caller| Request {
        caller,
        ask: Ask::Ping,
    });
    assert_eq!(*seen.lock().unwrap(), expected);
}

#[test]
fn without_the_app_or_with_a_wrong_command_it_prints_an_error_and_fails() {
    let folder = Folder::new();
    let (line, output) = agent(&folder, None, &["ping"]);
    let reason = line["error"].as_str().unwrap();
    assert!(reason.starts_with("Odyn does not run"), "{reason}");
    assert_eq!(output.status.code(), Some(1));

    let (line, output) = agent(&folder, None, &["fly"]);
    assert!(line["error"].as_str().unwrap().starts_with("usage:"));
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn each_command_sends_its_options_and_a_bad_id_or_option_sends_nothing() {
    let folder = Folder::new();
    let _listener = Listener::bind_control(&control_address(&folder.status()), |line| {
        control::serve(line, |request| Answer::Data(json!(request.ask)))
    })
    .unwrap();
    let id = SessionId::generate().to_string();
    let sent = |args: &[&str]| agent(&folder, None, args).0;

    let list = sent(&["list", "--status", "waiting", "--project", "tablo"]);
    let expected = json!({ "kind": "list", "project": "tablo", "status": "waiting" });
    assert_eq!(list["data"], expected);
    assert_eq!(
        sent(&["list"])["data"],
        json!({ "kind": "list", "project": null, "status": null })
    );
    assert_eq!(
        sent(&["show", &id])["data"],
        json!({ "kind": "show", "id": id })
    );
    let send = json!({ "kind": "send", "id": id, "text": "run the tests" });
    assert_eq!(sent(&["send", &id, "run the tests"])["data"], send);
    assert_eq!(sent(&["send", &id, "run", "the", "tests"])["data"], send);
    let new = json!({ "kind": "new", "project": "tablo", "task": "-v it's \"done\"" });
    let args = ["new", "--task", "-v it's \"done\"", "--project", "tablo"];
    assert_eq!(sent(&args)["data"], new);
    let args = [
        "new",
        "--project",
        "tablo",
        "--task",
        "look",
        "--model",
        "haiku",
        "--effort",
        "low",
    ];
    let new = json!({ "kind": "new", "project": "tablo", "task": "look", "model": "haiku", "effort": "low" });
    assert_eq!(sent(&args)["data"], new);
    let search = json!({ "kind": "search", "text": "pty.rs", "project": "tablo" });
    assert_eq!(
        sent(&["search", "pty.rs", "--project", "tablo"])["data"],
        search
    );
    let handoff = json!({ "kind": "handoff", "text": "ash: on fix-login" });
    assert_eq!(sent(&["handoff", "ash: on fix-login"])["data"], handoff);
    assert_eq!(
        sent(&["handoff", "ash:", "on", "fix-login"])["data"],
        handoff
    );
    let read = json!({ "kind": "read", "id": id, "last": 3 });
    assert_eq!(sent(&["read", &id, "--last", "3"])["data"], read);
    let close = json!({ "kind": "close", "id": id, "force": false });
    assert_eq!(sent(&["close", &id])["data"], close);
    let close = json!({ "kind": "close", "id": id, "force": true });
    assert_eq!(sent(&["close", &id, "--force"])["data"], close);
    assert_eq!(sent(&["close", "--force", &id])["data"], close);
    for wrong in [
        &["show", "nobody"][..],
        &["list", "--project"],
        &["list", "--all"],
        &["send", &id],
        &["new", "--project", "tablo"],
        &["read", &id, "--last", "many"],
        &["search"],
        &["close"],
        &["close", "nobody"],
        &["close", &id, "--now"],
        &["handoff"],
    ] {
        assert!(sent(wrong)["error"].is_string(), "{wrong:?}");
    }
}

#[test]
fn close_prints_the_closed_agent_or_the_refusal() {
    let folder = Folder::new();
    let _listener = Listener::bind_control(&control_address(&folder.status()), |line| {
        control::serve(line, |request| match request.ask {
            Ask::Close { id, force: true } => Answer::Data(json!({ "closed": id })),
            _ => Answer::error("\"Ada\" is working. Add --force to close it anyway."),
        })
    })
    .unwrap();
    let id = SessionId::generate().to_string();

    let (line, output) = agent(&folder, None, &["close", &id, "--force"]);
    assert_eq!(line, json!({ "data": { "closed": id } }));
    assert!(output.status.success());
    let (line, output) = agent(&folder, None, &["close", &id]);
    assert!(line["error"].as_str().unwrap().contains("--force"));
    assert_eq!(output.status.code(), Some(1));
    let (line, _) = agent(&folder, None, &["fly"]);
    assert!(
        line["error"]
            .as_str()
            .unwrap()
            .contains("close <id> [--force]")
    );
}

#[test]
fn every_command_and_flag_of_the_usage_is_in_the_master_instructions() {
    let folder = Folder::new();
    let (line, _) = agent(&folder, None, &["fly"]);
    let usage = line["error"].as_str().unwrap();
    let usage = usage.strip_prefix("usage: odyn-cli agent ").unwrap();
    let cli = std::path::Path::new("/Applications/Odyn.app/odyn-cli");
    let text = master::instructions(cli, &odyn_core::models::Models::default());
    let commands: Vec<&str> = usage.split(" | ").collect();
    assert!(commands.len() >= 8, "{usage}");
    for command in commands {
        let words: Vec<&str> = command.split(' ').collect();
        let start = format!("- `{cli} agent {}", words[0], cli = cli.display());
        let Some(entry) = text.lines().find(|line| line.starts_with(&start)) else {
            panic!("no `{}` in the instructions:\n{text}", words[0]);
        };
        for word in words.iter().map(|word| word.trim_matches(['[', ']'])) {
            if word.starts_with("--") {
                assert!(entry.contains(word), "{word} is not in: {entry}");
            }
            for value in word.split('|').filter(|_| word.contains('|')) {
                assert!(text.contains(&format!("`{value}`")), "{value}");
            }
        }
    }
    let listed = text
        .matches(&format!("- `{} agent ", cli.display()))
        .count();
    assert_eq!(listed, usage.split(" | ").count(), "{text}");
}

#[test]
fn a_master_with_changed_instructions_gets_a_notice_on_every_answer() {
    let folder = Folder::new();
    std::fs::create_dir_all(&folder.0).unwrap();
    let file = folder.0.join("master-instructions.md");
    std::fs::write(&file, "- `odyn-cli agent new --project P --task T`").unwrap();
    let old = master::version("- `odyn-cli agent new --project P --task T`");
    let path = file.to_string_lossy();
    let started = |version: &str| {
        let env = [
            (master::INSTRUCTIONS_ENV, path.as_ref()),
            (master::VERSION_ENV, version),
        ];
        (
            agent_with(&folder, None, &["ping"], &env).0,
            agent_with(&folder, None, &["fly"], &env).0,
        )
    };

    let (ping, wrong) = started(&old);
    assert!(ping.get("notice").is_none(), "{ping}");
    assert!(wrong.get("notice").is_none(), "{wrong}");
    std::fs::write(&file, "- `odyn-cli agent new --model M --effort E`").unwrap();
    let (ping, wrong) = started(&old);
    for line in [ping, wrong] {
        let notice = line["notice"].as_str().unwrap();
        assert!(notice.contains(path.as_ref()), "{notice}");
        assert!(line["error"].is_string());
    }
    let (ping, _) = agent(&folder, None, &["ping"]);
    assert!(ping.get("notice").is_none(), "{ping}");
}

#[test]
fn a_master_session_gets_the_notice_once_for_each_version() {
    let folder = Folder::new();
    std::fs::create_dir_all(&folder.0).unwrap();
    let file = folder.0.join("master-instructions.md");
    std::fs::write(&file, "first").unwrap();
    let started = master::version("first");
    let path = file.to_string_lossy();
    let env = [
        (master::INSTRUCTIONS_ENV, path.as_ref()),
        (master::VERSION_ENV, started.as_str()),
    ];
    let session = SessionId::generate().to_string();
    let notice = || {
        let (line, _) = agent_with(&folder, Some(&session), &["ping"], &env);
        line.get("notice")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };

    std::fs::write(&file, "second").unwrap();
    assert!(notice().unwrap().contains(&master::version("second")));
    assert_eq!(notice(), None);
    std::fs::write(&file, "third").unwrap();
    assert!(notice().unwrap().contains(&master::version("third")));
    assert_eq!(notice(), None);
}
