//! The settings file that Odyn gives to Claude Code at launch, with `--settings`. It
//! holds Odyn's hooks and its status line command, and nothing else. The owner's own
//! settings are never changed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::{launch, statusline};

/// The file's name, in Odyn's data folder.
pub const FILE: &str = "claude-settings.json";
/// The name of the hook program's file, next to the app's own program.
pub const PROGRAM: &str = if cfg!(windows) {
    "odyn-cli.exe"
} else {
    "odyn-cli"
};

/// The hooks that say something about the status. `SubagentStop` says nothing.
pub const EVENTS: [&str; 11] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PermissionDenied",
    "PostToolUse",
    "PostToolUseFailure",
    "Notification",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

/// Claude Code stops a hook after this many seconds. `odyn notify` ends much sooner.
const TIMEOUT_SECONDS: u32 = 5;

/// The program at `cli` with one word after it, as a shell command.
fn run(cli: &Path, word: &str) -> String {
    let path = cli.to_string_lossy();
    if cfg!(windows) {
        return format!("\"{path}\" {word}");
    }
    format!("{} {word}", launch::quote(&path))
}

/// The command of every hook: the program at `cli`, with `notify`.
pub fn command(cli: &Path) -> String {
    run(cli, "notify")
}

/// The status line command: the same program, with `statusline`.
pub fn status_line_command(cli: &Path) -> String {
    run(cli, "statusline")
}

/// The content of the settings file. The session comes from the environment of
/// each hook, so one file serves every session. `owner` is the owner's own status line
/// setting: Odyn's command shows that line, so it takes the same space and the same timer.
pub fn settings(cli: &Path, owner: Option<&Value>) -> Value {
    let hook = json!({ "type": "command", "command": command(cli), "timeout": TIMEOUT_SECONDS });
    let entry = json!([{ "hooks": [hook] }]);
    let hooks: serde_json::Map<String, Value> = EVENTS
        .iter()
        .map(|event| (event.to_string(), entry.clone()))
        .collect();
    let mut line = json!({ "type": "command", "command": status_line_command(cli) });
    for key in statusline::COPIED {
        let own = owner.and_then(|owner| owner.get(key));
        if let Some(value) = own.filter(|value| value.is_number()) {
            line[key] = value.clone();
        }
    }
    json!({ "hooks": hooks, "statusLine": line })
}

/// Odyn's hooks, as written at the start of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hooks {
    file: PathBuf,
    cli: PathBuf,
}

impl Hooks {
    /// Writes the settings file into `folder`. Without the program at `cli` there are
    /// no hooks, and nothing is written. `owner` is as for `settings`.
    pub fn install(folder: &Path, cli: &Path, owner: Option<&Value>) -> io::Result<Self> {
        if !cli.is_file() {
            let message = format!("there is no program {}", cli.display());
            return Err(io::Error::new(io::ErrorKind::NotFound, message));
        }
        fs::create_dir_all(folder)?;
        let file = folder.join(FILE);
        let text = serde_json::to_string_pretty(&settings(cli, owner)).map_err(io::Error::other)?;
        fs::write(&file, text + "\n")?;
        let cli = cli.to_path_buf();
        Ok(Self { file, cli })
    }

    /// The file for the next start of Claude Code. `None` when the owner removed the
    /// file or the program, or left a file that is not a JSON object.
    pub fn settings_file(&self) -> Option<&Path> {
        let text = fs::read_to_string(&self.file).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        (value.is_object() && self.cli.is_file()).then_some(self.file.as_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("odyn hooks {name} {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn every_hook_runs_the_notify_command_with_a_short_timeout() {
        let value = settings(Path::new("/opt/odyn/odyn-cli"), None);
        let hooks = value["hooks"].as_object().unwrap();
        assert_eq!(hooks.len(), EVENTS.len());
        for event in EVENTS {
            let entry = &hooks[event];
            assert_eq!(entry.as_array().unwrap().len(), 1, "{event}");
            let hook = &entry[0]["hooks"][0];
            assert_eq!(hook["type"], "command");
            assert_eq!(hook["timeout"], 5);
            assert_eq!(hook.get("async"), None);
            if cfg!(unix) {
                assert_eq!(hook["command"], "/opt/odyn/odyn-cli notify");
            }
        }
        // Hooks and the status line are all that the file has. `SubagentStop` says nothing.
        assert_eq!(value.as_object().unwrap().len(), 2);
        assert!(!hooks.contains_key("SubagentStop"));
    }

    #[test]
    fn the_status_line_runs_odyn_s_command_with_the_owner_s_space_and_timer() {
        let cli = Path::new("/opt/odyn/odyn-cli");
        let command = status_line_command(cli);
        if cfg!(unix) {
            assert_eq!(command, "/opt/odyn/odyn-cli statusline");
        }
        let plain = json!({ "type": "command", "command": command });
        assert_eq!(settings(cli, None)["statusLine"], plain);
        let own = json!({ "type": "command", "command": "~/line.sh" });
        assert_eq!(settings(cli, Some(&own))["statusLine"], plain);

        // The owner's command is found again at each run. It is not copied.
        let own = json!({ "type": "command", "command": "~/line.sh", "padding": 0,
            "refreshInterval": 5, "other": 1 });
        let want = json!({ "type": "command", "command": command, "padding": 0,
            "refreshInterval": 5 });
        assert_eq!(settings(cli, Some(&own))["statusLine"], want);
        let odd = json!({ "padding": "wide", "refreshInterval": null });
        assert_eq!(settings(cli, Some(&odd))["statusLine"], plain);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_path_with_a_space_or_a_quote_is_one_shell_word() {
        let spaced = Path::new("/Applications/My Odyn.app/Contents/MacOS/odyn-cli");
        let want = "'/Applications/My Odyn.app/Contents/MacOS/odyn-cli' notify";
        assert_eq!(command(spaced), want);
        assert_eq!(
            command(Path::new("/o'dyn/odyn-cli")),
            r"'/o'\''dyn/odyn-cli' notify"
        );
    }

    #[test]
    fn the_file_is_written_and_given_until_the_owner_removes_the_hooks() {
        let folder = folder("install");
        let cli = folder.join(PROGRAM);
        let own = json!({ "type": "command", "command": "~/line.sh", "padding": 2 });
        let missing = Hooks::install(&folder.join("data"), &cli, Some(&own)).unwrap_err();
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);
        assert!(!folder.join("data").exists());

        fs::write(&cli, "").unwrap();
        let hooks = Hooks::install(&folder.join("data"), &cli, Some(&own)).unwrap();
        let file = folder.join("data").join(FILE);
        assert_eq!(hooks.settings_file(), Some(file.as_path()));
        let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(written, settings(&cli, Some(&own)));
        assert_eq!(written["statusLine"]["padding"], 2);

        // The owner's own content is given as it is. A broken file is not given.
        fs::write(&file, "{}").unwrap();
        assert_eq!(hooks.settings_file(), Some(file.as_path()));
        fs::write(&file, "{ not json").unwrap();
        assert_eq!(hooks.settings_file(), None);
        fs::remove_file(&file).unwrap();
        assert_eq!(hooks.settings_file(), None);

        let again = Hooks::install(&folder.join("data"), &cli, None).unwrap();
        assert!(again.settings_file().is_some());
        fs::remove_file(&cli).unwrap();
        assert_eq!(again.settings_file(), None);
        fs::remove_dir_all(&folder).unwrap();
    }
}
