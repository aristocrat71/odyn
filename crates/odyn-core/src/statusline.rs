//! The owner's own status line. Odyn's status line command takes its place in Claude
//! Code, so that command runs the owner's one. The owner's settings files are only read.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The variable that moves Claude Code's folder of the user away from `~/.claude`.
pub const CONFIG_ENV: &str = "CLAUDE_CONFIG_DIR";
/// The parts of the owner's setting that Odyn's own setting copies.
pub const COPIED: [&str; 2] = ["padding", "refreshInterval"];

/// Claude Code's folder of the user: `CLAUDE_CONFIG_DIR`, else `.claude` in the home folder.
pub fn config_dir() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    if let Some(folder) = var(CONFIG_ENV) {
        return Some(folder.into());
    }
    let home = var("HOME").or_else(|| var("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".claude"))
}

/// The settings files that can hold a status line, in Claude Code's order: the first wins.
fn sources(config: Option<&Path>, project: Option<&Path>) -> Vec<PathBuf> {
    let project = project.map(|folder| folder.join(".claude"));
    let mut files = Vec::new();
    files.extend(project.iter().map(|own| own.join("settings.local.json")));
    files.extend(project.iter().map(|own| own.join("settings.json")));
    files.extend(config.map(|user| user.join("settings.json")));
    files
}

/// The owner's `statusLine` setting, for a session whose project folder is `project`.
/// `config` is the folder of `config_dir`. A file that cannot be read is passed over.
pub fn owner(config: Option<&Path>, project: Option<&Path>) -> Option<Value> {
    sources(config, project).into_iter().find_map(|file| {
        let settings: Value = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
        settings
            .get("statusLine")
            .filter(|own| own.is_object())
            .cloned()
    })
}

/// The shell command of a status line setting. `None` when it has none to run.
pub fn command(setting: &Value) -> Option<&str> {
    let command = setting.get("command")?.as_str()?;
    let runs = setting.get("type")?.as_str()? == "command" && !command.trim().is_empty();
    runs.then_some(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A fake home folder and a fake project folder. The owner's real files are not read.
    struct Folders(PathBuf);

    impl Folders {
        fn new(name: &str) -> Self {
            let name = format!("odyn statusline {name} {}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(folder.join("home/.claude")).unwrap();
            fs::create_dir_all(folder.join("project/.claude")).unwrap();
            Self(folder)
        }

        fn write(&self, file: &str, text: &str) {
            fs::write(self.0.join(file), text).unwrap();
        }

        fn status_line(&self, file: &str, command: &str) {
            let line = json!({ "type": "command", "command": command });
            self.write(
                file,
                &json!({ "statusLine": line, "model": "opus" }).to_string(),
            );
        }

        /// The command that a session in the project gets, and one in no project.
        fn found(&self) -> (Option<String>, Option<String>) {
            let (config, project) = (self.0.join("home/.claude"), self.0.join("project"));
            let of = |project| {
                let setting = owner(Some(&config), project)?;
                command(&setting).map(String::from)
            };
            (of(Some(project.as_path())), of(None))
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_project_files_win_over_the_user_file_and_the_local_file_wins_over_both() {
        let folders = Folders::new("order");
        assert_eq!(folders.found(), (None, None));
        let (user, shared, local) = (Some("user".to_string()), "shared", "local");

        folders.status_line("home/.claude/settings.json", "user");
        assert_eq!(folders.found(), (user.clone(), user.clone()));
        folders.status_line("project/.claude/settings.json", shared);
        assert_eq!(folders.found(), (Some(shared.into()), user.clone()));
        folders.status_line("project/.claude/settings.local.json", local);
        assert_eq!(folders.found(), (Some(local.into()), user.clone()));

        // A file with no status line, and a file that is not JSON, say nothing.
        folders.write("project/.claude/settings.local.json", r#"{"model":"opus"}"#);
        assert_eq!(folders.found().0.as_deref(), Some(shared));
        folders.write("project/.claude/settings.json", "{ not json");
        assert_eq!(folders.found().0, user);
        assert_eq!(owner(None, None), None);
    }

    #[test]
    fn only_a_setting_with_a_command_gives_one() {
        let run = json!({ "type": "command", "command": "~/.claude/line.sh", "padding": 2 });
        assert_eq!(command(&run), Some("~/.claude/line.sh"));
        for setting in [
            json!({ "type": "command" }),
            json!({ "type": "command", "command": "  " }),
            json!({ "type": "command", "command": 3 }),
            json!({ "type": "other", "command": "x" }),
            json!({ "command": "x" }),
            json!("x"),
        ] {
            assert_eq!(command(&setting), None, "{setting}");
        }
    }
}
