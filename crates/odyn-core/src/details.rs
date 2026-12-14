//! The details of a session that the interface shows: its folder, its git branch, its model
//! and its context use. Odyn's status line command reads them from Claude Code's status line
//! data, and asks git for the branch.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::SessionId;

/// The folder as it is shown when it is the project folder itself, as in the mock.
pub const PROJECT_FOLDER: &str = "./";

/// What one run of the status line command knows. A value that the data lacks is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Details {
    /// The folder the agent works in. The command sends the full path, and the
    /// registry keeps the path inside the project.
    pub folder: Option<String>,
    /// The git branch of that folder, or its short commit when no branch is checked out.
    pub branch: Option<String>,
    /// The name of the model as Claude Code shows it, such as "Opus 5.5".
    pub model: Option<String>,
    /// How full the context is, in percent. Empty before the first answer.
    pub context: Option<u8>,
    /// The tokens in the context after the last answer. Empty before the first answer.
    #[serde(default)]
    pub tokens: Option<u64>,
    /// The size of the context window that Claude Code reports. Claude Code can measure the
    /// percent against a smaller window, the one at which it compacts.
    #[serde(default)]
    pub window: Option<u64>,
}

/// The message of `odyn statusline` to the app: the details of one pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Update {
    pub session: SessionId,
    pub details: Details,
}

impl Details {
    /// Reads the folder, the model and the context use from the status line data. No other
    /// field is read, and the branch stays empty.
    pub fn from_status_line(data: &Value) -> Self {
        let text = |path| data.pointer(path).and_then(Value::as_str).map(String::from);
        let used = data.pointer("/context_window/used_percentage");
        let percent = used.and_then(Value::as_f64).filter(|used| used.is_finite());
        let usage = data
            .pointer("/context_window/current_usage")
            .filter(|u| u.is_object());
        let tokens = usage.map(|usage| {
            let count = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
            let read = count("cache_creation_input_tokens") + count("cache_read_input_tokens");
            count("input_tokens") + read
        });
        let window = data.pointer("/context_window/context_window_size");
        Self {
            folder: text("/workspace/current_dir").or_else(|| text("/cwd")),
            branch: None,
            model: text("/model/display_name"),
            context: percent.map(|used| used.round().clamp(0.0, 100.0) as u8),
            tokens,
            window: window.and_then(Value::as_u64).filter(|size| *size > 0),
        }
    }

    /// The same details, with the folder as a path inside the project at `project`.
    pub fn inside(self, project: &Path) -> Self {
        let folder = self
            .folder
            .map(|folder| inside(project, Path::new(&folder)));
        Self { folder, ..self }
    }
}

/// `folder` relative to `project`. A folder outside the project keeps its full path.
pub fn inside(project: &Path, folder: &Path) -> String {
    // Claude Code can name the same folder through another link than the project does.
    let resolved = || {
        let (project, folder) = (project.canonicalize().ok()?, folder.canonicalize().ok()?);
        Some(folder.strip_prefix(project).ok()?.to_path_buf())
    };
    let plain = folder.strip_prefix(project).ok().map(Path::to_path_buf);
    match plain.or_else(resolved) {
        Some(rest) if rest.as_os_str().is_empty() => PROJECT_FOLDER.into(),
        Some(rest) => rest.to_string_lossy().into_owned(),
        None => folder.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn details(folder: Option<&str>, model: Option<&str>, context: Option<u8>) -> Details {
        Details {
            folder: folder.map(String::from),
            branch: None,
            model: model.map(String::from),
            context,
            ..Details::default()
        }
    }

    /// The data of the Step 2.5 spike, after the second answer.
    fn sample() -> Value {
        json!({
            "session_id": "5f1c2e0a", "transcript_path": "/t.jsonl", "cwd": "/code/odyn",
            "session_name": "A secret name",
            "model": { "id": "claude-haiku-5-5", "display_name": "Haiku 5.5" },
            "workspace": { "current_dir": "/code/odyn/src/app", "project_dir": "/code/odyn" },
            "cost": { "total_cost_usd": 0.0105 },
            "context_window": { "total_input_tokens": 46797, "used_percentage": 12 },
        })
    }

    #[test]
    fn status_line_data_gives_the_tokens_in_context_and_the_window() {
        let mut data = sample();
        data["context_window"]["context_window_size"] = json!(1_000_000);
        data["context_window"]["current_usage"] = json!({
            "input_tokens": 2, "output_tokens": 822,
            "cache_creation_input_tokens": 420, "cache_read_input_tokens": 285_520,
        });
        let read = Details::from_status_line(&data);
        assert_eq!((read.tokens, read.window), (Some(285_942), Some(1_000_000)));
        data["context_window"]["current_usage"] = Value::Null;
        data["context_window"]["context_window_size"] = json!(0);
        let read = Details::from_status_line(&data);
        assert_eq!((read.tokens, read.window), (None, None));
    }

    #[test]
    fn status_line_data_gives_the_folder_the_model_and_the_context_use() {
        let read = Details::from_status_line(&sample());
        let want = details(Some("/code/odyn/src/app"), Some("Haiku 5.5"), Some(12));
        assert_eq!(read, want);
        let shown = read.inside(Path::new("/code/odyn"));
        assert_eq!(shown, details(Some("src/app"), Some("Haiku 5.5"), Some(12)));
        // Only these values travel: no cost, no session name, no transcript path.
        let sent = serde_json::to_value(&shown).unwrap();
        let want = json!({ "folder": "src/app", "branch": null, "model": "Haiku 5.5", "context": 12,
                    "tokens": null, "window": null });
        assert_eq!(sent, want);
    }

    #[test]
    fn the_context_use_is_empty_before_the_first_answer() {
        let mut data = sample();
        data["context_window"]["used_percentage"] = Value::Null;
        assert_eq!(Details::from_status_line(&data).context, None);
        data["context_window"]["used_percentage"] = json!(40.6);
        assert_eq!(Details::from_status_line(&data).context, Some(41));
        data["context_window"]["used_percentage"] = json!(250);
        assert_eq!(Details::from_status_line(&data).context, Some(100));
    }

    #[test]
    fn missing_and_wrong_fields_give_empty_values() {
        assert_eq!(Details::from_status_line(&json!({})), Details::default());
        assert_eq!(
            Details::from_status_line(&json!([1, 2])),
            Details::default()
        );
        let odd = json!({ "model": "Haiku", "workspace": 3, "context_window": { "used_percentage": "12" } });
        assert_eq!(Details::from_status_line(&odd), Details::default());
        // Without the workspace, the folder of the hook data serves.
        let old = json!({ "cwd": "/code/odyn", "model": { "display_name": "Opus 5.5" } });
        let want = details(Some("/code/odyn"), Some("Opus 5.5"), None);
        assert_eq!(Details::from_status_line(&old), want);
        assert_eq!(
            Details::default().inside(Path::new("/code")),
            Details::default()
        );
    }

    #[test]
    fn the_folder_is_shown_inside_the_project_or_with_its_full_path() {
        let project = Path::new("/code/odyn");
        assert_eq!(inside(project, Path::new("/code/odyn")), "./");
        assert_eq!(
            inside(Path::new("/code/odyn/"), Path::new("/code/odyn")),
            "./"
        );
        assert_eq!(
            inside(project, Path::new("/code/odyn/crates/odyn-core")),
            "crates/odyn-core"
        );
        assert_eq!(
            inside(project, Path::new("/code/tablo/src")),
            "/code/tablo/src"
        );
        assert_eq!(
            inside(project, Path::new("/code/odyn-archive")),
            "/code/odyn-archive"
        );
        assert_eq!(inside(project, Path::new("/code")), "/code");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_named_through_a_link_is_still_inside_the_project() {
        let id = SessionId::generate();
        let real = std::env::temp_dir().join(format!("odyn-details-{id}"));
        std::fs::create_dir_all(real.join("project/src")).unwrap();
        let link = real.join("link");
        std::os::unix::fs::symlink(real.join("project"), &link).unwrap();
        assert_eq!(inside(&link, &real.join("project/src")), "src");
        assert_eq!(inside(&real.join("project"), &link), "./");
        std::fs::remove_dir_all(&real).unwrap();
    }
}
