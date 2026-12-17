//! Claude Code's saved conversations of a folder, as its `/resume` lists them. Odyn only
//! reads the files, and reads one again only when it has changed.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::Serialize;
use serde_json::Value;

use crate::timestamp::Timestamp;

/// The longest prompt that a conversation keeps, in characters.
const PROMPT_CHARS: usize = 200;

/// `title` is the one set with `/rename`, else Claude Code's own, else empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    /// The first prompt, then the last one when there is no first.
    pub prompt: String,
    pub last_prompt: String,
    pub changed: Timestamp,
}

/// Claude Code's folder for the conversations started in `folder`.
pub fn folder_of(config: &Path, folder: &Path) -> PathBuf {
    let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let name: String = folder.to_string_lossy().chars().map(plain).collect();
    config.join("projects").join(name)
}

/// What one file holds. `None`: no prompt and no title, so nothing to resume.
pub fn read(lines: impl BufRead, id: &str, changed: Timestamp) -> Option<Conversation> {
    let (mut custom, mut own, mut first, mut last) = (None, None, None, None);
    for line in lines.lines().map_while(Result::ok) {
        // Most lines are large and of no use here, so only these are parsed.
        let titles = ["\"custom-title\"", "\"ai-title\"", "\"last-prompt\""];
        let user = first.is_none() && line.contains("\"type\":\"user\"");
        if !user && !titles.iter().any(|kind| line.contains(kind)) {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        match value["type"].as_str() {
            Some("custom-title") => custom = text("customTitle").or(custom),
            Some("ai-title") => own = text("aiTitle").or(own),
            Some("last-prompt") => last = text("lastPrompt").or(last),
            Some("user") if first.is_none() && value["isMeta"] != true => {
                let said = value["message"]["content"].as_str();
                // Commands and notices that Claude Code adds start with a tag.
                first = said
                    .filter(|said| !said.starts_with('<'))
                    .map(str::to_owned);
            }
            _ => {}
        }
    }
    let title = custom.or(own).unwrap_or_default();
    let cut = |text: Option<String>| {
        text.unwrap_or_default()
            .chars()
            .take(PROMPT_CHARS)
            .collect()
    };
    let prompt: String = cut(first.or(last.clone()));
    let last_prompt = cut(last);
    let id = id.to_owned();
    (!title.is_empty() || !prompt.is_empty()).then_some(Conversation {
        id,
        title,
        prompt,
        last_prompt,
        changed,
    })
}

/// A file's time and size when it was read, and what it held.
type Seen = (SystemTime, u64, Option<Conversation>);

/// The conversations read so far, each with the time and size of its file then.
#[derive(Default)]
pub struct Conversations {
    known: Mutex<HashMap<PathBuf, Seen>>,
}

impl Conversations {
    /// The conversations of `folder`, the newest first.
    pub fn list(&self, config: &Path, folder: &Path) -> Vec<Conversation> {
        let Ok(entries) = fs::read_dir(folder_of(config, folder)) else {
            return Vec::new();
        };
        let mut found: Vec<Conversation> = entries
            .flatten()
            .filter_map(|entry| self.file(&entry.path()))
            .collect();
        found.sort_by_key(|a| std::cmp::Reverse(a.changed));
        found
    }

    /// The conversation `id` that was started in `folder`.
    pub fn one(&self, config: &Path, folder: &Path, id: &str) -> Option<Conversation> {
        let plain = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        plain.then_some(())?;
        self.file(&folder_of(config, folder).join(format!("{id}.jsonl")))
    }

    fn file(&self, path: &Path) -> Option<Conversation> {
        let id = path.file_stem()?.to_str()?;
        (path.extension()? == "jsonl").then_some(())?;
        let meta = fs::metadata(path).ok()?;
        let (changed, size) = (meta.modified().ok()?, meta.len());
        let mut known = self
            .known
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((at, was, seen)) = known.get(path)
            && (*at, *was) == (changed, size)
        {
            return seen.clone();
        }
        let lines = BufReader::new(File::open(path).ok()?);
        let seen = read(lines, id, Timestamp::from(changed));
        known.insert(path.to_path_buf(), (changed, size, seen.clone()));
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation(lines: &[&str]) -> Option<Conversation> {
        read(
            lines.join("\n").as_bytes(),
            "c1",
            "2026-12-10T09:00:00Z".parse().unwrap(),
        )
    }

    #[test]
    fn the_owners_title_wins_over_claude_codes_and_the_last_one_counts() {
        let found = conversation(&[
            r#"{"type":"user","message":{"role":"user","content":"<command-name>/clear</command-name>"}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"meta"}}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result"}]}}"#,
            r#"{"type":"user","message":{"role":"user","content":"fix the login bug"}}"#,
            r#"{"type":"ai-title","aiTitle":"Login bug","sessionId":"c1"}"#,
            r#"{"type":"user","message":{"role":"user","content":"and the tests"}}"#,
            r#"{"type":"ai-title","aiTitle":"Login bug and tests","sessionId":"c1"}"#,
            r#"{"type":"last-prompt","lastPrompt":"and the tests","sessionId":"c1"}"#,
        ])
        .unwrap();
        assert_eq!(found.title, "Login bug and tests");
        assert_eq!(found.prompt, "fix the login bug");
        assert_eq!(found.last_prompt, "and the tests");
        let renamed = conversation(&[
            r#"{"type":"ai-title","aiTitle":"Login bug"}"#,
            r#"{"type":"custom-title","customTitle":"auth work"}"#,
        ]);
        assert_eq!(renamed.unwrap().title, "auth work");
    }

    #[test]
    fn a_file_with_no_prompt_and_no_title_is_nothing_to_resume() {
        assert_eq!(
            conversation(&[r#"{"type":"mode","mode":"normal"}"#, "not json"]),
            None
        );
        let only_last = conversation(&[r#"{"type":"last-prompt","lastPrompt":"hello"}"#]);
        assert_eq!(only_last.unwrap().prompt, "hello");
    }

    #[test]
    fn the_folder_name_has_a_dash_for_each_sign() {
        let folder = folder_of(Path::new("/h/.claude"), Path::new("/Users/me/my.app_2"));
        assert_eq!(folder, Path::new("/h/.claude/projects/-Users-me-my-app-2"));
    }

    #[test]
    fn lists_the_newest_first_and_reads_a_file_again_only_after_a_change() {
        let config = std::env::temp_dir().join(format!("odyn convo {}", std::process::id()));
        let project = Path::new("/work/app");
        let folder = folder_of(&config, project);
        fs::create_dir_all(&folder).unwrap();
        let write = |id: &str, title: &str| {
            let line = format!(r#"{{"type":"ai-title","aiTitle":"{title}"}}"#);
            fs::write(folder.join(format!("{id}.jsonl")), line).unwrap();
        };
        write("old", "First");
        std::thread::sleep(std::time::Duration::from_millis(20));
        write("new", "Second");
        fs::write(folder.join("notes.txt"), "x").unwrap();
        let conversations = Conversations::default();
        let ids = |list: Vec<Conversation>| list.into_iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(conversations.list(&config, project)), ["new", "old"]);
        let one = conversations.one(&config, project, "new").unwrap();
        assert_eq!(one.title, "Second");
        assert_eq!(conversations.one(&config, project, "../new"), None);
        write("old", "First, longer now");
        let titles: Vec<_> = conversations
            .list(&config, project)
            .into_iter()
            .map(|c| c.title)
            .collect();
        assert!(
            titles.contains(&"First, longer now".to_owned()),
            "{titles:?}"
        );
        fs::remove_dir_all(&config).unwrap();
    }
}
