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
    let prompt: String = first
        .or(last)
        .unwrap_or_default()
        .chars()
        .take(PROMPT_CHARS)
        .collect();
    let id = id.to_owned();
    (!title.is_empty() || !prompt.is_empty()).then_some(Conversation {
        id,
        title,
        prompt,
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
        let mut known = self
            .known
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut found: Vec<Conversation> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let id = path.file_stem()?.to_str()?.to_owned();
                (path.extension()? == "jsonl").then_some(())?;
                let meta = entry.metadata().ok()?;
                let (changed, size) = (meta.modified().ok()?, meta.len());
                if let Some((at, was, seen)) = known.get(&path)
                    && (*at, *was) == (changed, size)
                {
                    return seen.clone();
                }
                let lines = BufReader::new(File::open(&path).ok()?);
                let seen = read(lines, &id, Timestamp::from(changed));
                known.insert(path, (changed, size, seen.clone()));
                seen
            })
            .collect();
        found.sort_by(|a, b| b.changed.cmp(&a.changed));
        found
    }
}

