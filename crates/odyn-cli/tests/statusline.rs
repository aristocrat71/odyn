#![cfg(unix)]

//! `odyn-cli statusline` as Claude Code runs it. The home folder and the project are
//! temporary folders with their own settings files: the owner's real files are not read.

use std::fs;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use odyn_core::socket::Listener;
use odyn_core::{CommandBuilder, Details, Registry, SessionId, Size};
use serde_json::json;

/// "Well under a second", with room for a busy test machine.
const FAST: Duration = Duration::from_millis(700);
/// The owner's line has colours, and bytes that are not UTF-8.
const LINE: &str = r"printf '\033[1;36m\342\225\255 '; cat; printf ' \377\033[0m\n'";

/// A home folder, a project folder and a place for the socket, with a short path.
struct Folders(PathBuf);

impl Folders {
    fn new() -> Self {
        let id = SessionId::generate().to_string();
        let folder = std::env::temp_dir().join(format!("odyn-{}", &id[24..]));
        for inner in [
            "home/.claude",
            "other",
            "project/.claude",
            "project/src/app",
        ] {
            fs::create_dir_all(folder.join(inner)).unwrap();
        }
        // The path as Claude Code reports it, with no link in it.
        Self(folder.canonicalize().unwrap())
    }

    fn socket(&self) -> PathBuf {
        self.0.join("run/odyn.sock")
    }

    fn status_line(&self, file: &str, command: &str) {
        let line = json!({ "type": "command", "command": command });
        fs::write(self.0.join(file), json!({ "statusLine": line }).to_string()).unwrap();
    }

    /// Status line data for a session of the project that works in `folder`.
    fn data(&self, folder: &str, model: &str, used: Option<u8>) -> String {
        let (project, folder) = (self.0.join("project"), self.0.join(folder));
        let workspace = json!({ "current_dir": folder, "project_dir": project });
        let model = json!({ "id": "claude-x", "display_name": model });
        let context = json!({ "used_percentage": used, "total_input_tokens": 46797 });
        json!({ "session_id": "5f1c", "transcript_path": "/t.jsonl", "cwd": folder,
            "model": model, "workspace": workspace, "context_window": context })
        .to_string()
    }

    /// Runs the program with `input`. Gives what it printed, and how long it took.
    fn run(&self, session: Option<SessionId>, input: &str) -> (Vec<u8>, Duration) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_odyn-cli"));
        command.arg("statusline").current_dir(self.0.join("other"));
        command
            .env("HOME", self.0.join("home"))
            .env("SHELL", "/bin/sh");
        command.env("ODYN_SOCKET", self.socket());
        command
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("ODYN_SESSION_ID");
        if let Some(session) = session {
            command.env("ODYN_SESSION_ID", session.to_string());
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let start = Instant::now();
        let mut child = command.spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(String::from_utf8_lossy(&output.stderr), "");
        (output.stdout, start.elapsed())
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_owner_s_command_gets_the_input_and_its_output_is_shown_byte_for_byte() {
    let folders = Folders::new();
    folders.status_line("home/.claude/settings.json", LINE);
    let input = folders.data("project", "Opus 5.5 ✓", Some(41)) + "\n";
    let want = [
        b"\x1b[1;36m\xe2\x95\xad ",
        input.as_bytes(),
        b" \xff\x1b[0m\n",
    ]
    .concat();
    let (shown, took) = folders.run(None, &input);
    assert_eq!(shown, want);
    assert!(took < FAST, "odyn statusline took {took:?}");
    // The owner's command on its own, as Claude Code runs it without Odyn, prints the same.
    let mut own = Command::new("/bin/sh");
    own.args(["-c", LINE])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut own = own.spawn().unwrap();
    own.stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    assert_eq!(own.wait_with_output().unwrap().stdout, shown);
    // Input that is not status line data is passed on too.
    assert_eq!(
        folders.run(None, "not json").0,
        b"\x1b[1;36m\xe2\x95\xad not json \xff\x1b[0m\n"
    );
}

#[test]
fn the_command_is_found_as_claude_code_finds_it_and_is_read_again_each_time() {
    let folders = Folders::new();
    let input = folders.data("project/src/app", "Opus 5.5", None);
    assert_eq!(folders.run(None, &input).0, b"");
    folders.status_line("home/.claude/settings.json", "printf user");
    assert_eq!(folders.run(None, &input).0, b"user");
    folders.status_line("project/.claude/settings.json", "printf shared");
    assert_eq!(folders.run(None, &input).0, b"shared");
    folders.status_line("project/.claude/settings.local.json", "printf local");
    assert_eq!(folders.run(None, &input).0, b"local");
    // A session of another project, here the folder that the program runs in.
    assert_eq!(folders.run(None, "{}").0, b"user");
}

#[test]
fn with_no_app_it_is_silent_and_a_failing_command_shows_what_it_printed() {
    let folders = Folders::new();
    let id = Some(SessionId::generate());
    let input = folders.data("project", "Opus 5.5", Some(41));
    // No app, then an app that was killed, then one that does not answer.
    let silent = |input: &str| {
        let (shown, took) = folders.run(id, input);
        assert_eq!(shown, b"");
        assert!(took < FAST, "odyn statusline took {took:?}");
    };
    silent(&input);
    silent("");
    fs::create_dir_all(folders.socket().parent().unwrap()).unwrap();
    drop(UnixListener::bind(folders.socket()).unwrap());
    silent(&input);
    let _deaf = UnixListener::bind(folders.0.join("run/deaf.sock")).unwrap();
    fs::rename(folders.0.join("run/deaf.sock"), folders.socket()).unwrap();
    silent(&input);

    folders.status_line("home/.claude/settings.json", "printf partial; exit 3");
    assert_eq!(folders.run(id, &input).0, b"partial");
    folders.status_line("home/.claude/settings.json", "exit 1");
    assert_eq!(folders.run(id, &input).0, b"");
    // A command that hangs is stopped. What it printed before is shown.
    folders.status_line("home/.claude/settings.json", "printf slow; exec sleep 60");
    let (shown, took) = folders.run(id, &input);
    assert_eq!(shown, b"slow");
    assert!(
        took > Duration::from_secs(4) && took < Duration::from_secs(8),
        "{took:?}"
    );
}

#[test]
fn the_app_gets_the_folder_the_model_and_the_context_use_of_the_session() {
    let folders = Folders::new();
    let registry = Arc::new(Registry::default());
    let project = registry.add_project(&folders.0.join("project")).id;
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "sleep 300"]);
    let size = Size { rows: 24, cols: 80 };
    let id = registry
        .create(project, command, size, |_| {}, |_| {})
        .unwrap()
        .id;
    let core = registry.clone();
    let _listener = Listener::bind(&folders.socket(), move |message| {
        core.notify(message).map_err(|error| error.to_string())
    });
    folders.status_line("home/.claude/settings.json", "printf line");
    let known = |folder: &str, model: &str, used| {
        let (shown, _) = folders.run(Some(id), &folders.data(folder, model, used));
        assert_eq!(shown, b"line");
        registry.reported(id).unwrap().details.unwrap()
    };
    let details = |folder: &str, model: &str, context| Details {
        folder: Some(folder.into()),
        model: Some(model.into()),
        context,
    };

    // Before the first answer the context use is empty. The owner then changes the model.
    assert_eq!(
        known("project", "Opus 5.5", None),
        details("./", "Opus 5.5", None)
    );
    let moved = known("project/src/app", "Sonnet 5.5", Some(41));
    assert_eq!(moved, details("src/app", "Sonnet 5.5", Some(41)));
    let outside = folders.0.join("other").to_string_lossy().into_owned();
    assert_eq!(
        known("other", "Sonnet 5.5", Some(42)),
        details(&outside, "Sonnet 5.5", Some(42))
    );
    // Data with none of the fields gives empty details, and other data changes nothing.
    folders.run(Some(id), "{}");
    assert_eq!(
        registry.reported(id).unwrap().details,
        Some(Details::default())
    );
    folders.run(Some(id), "[]");
    folders.run(
        Some(SessionId::generate()),
        &folders.data("project", "Opus 5.5", None),
    );
    assert_eq!(
        registry.reported(id).unwrap().details,
        Some(Details::default())
    );
}
