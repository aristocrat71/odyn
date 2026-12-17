//! The messages of Claude Code's transcript of one conversation, for `odyn-cli agent read`.
//! The file only grows, so a read goes on from where the last one stopped. Lines that this
//! reader does not know are skipped: a change of Claude Code's format gives fewer messages.

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;

use crate::conversations::folder_of;
use crate::launch::is_conversation_id;
use crate::timestamp::Timestamp;

/// The longest text that a message keeps, in characters.
const TEXT_CHARS: usize = 2000;
/// The messages that are kept of each transcript, the newest.
const KEPT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The owner, or the master through `agent send`.
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub role: Role,
    pub at: Option<Timestamp>,
    pub text: String,
}

/// The transcript of conversation `id`, started in `folder`. `None` for text that is not an id.
pub fn path_of(config: &Path, folder: &Path, id: &str) -> Option<PathBuf> {
    is_conversation_id(id).then(|| folder_of(config, folder).join(format!("{id}.jsonl")))
}

/// One line of a transcript as a message, with the id of the answer it is part of.
pub fn said(line: &str) -> Option<(Option<String>, Said)> {
    // Most lines are large and of no use here, so only these are parsed.
    if !line.contains(r#""type":"user""#) && !line.contains(r#""type":"assistant""#) {
        return None;
    }
    let value: Value = serde_json::from_str(line).ok()?;
    if value["isSidechain"] == true || value["isMeta"] == true {
        return None;
    }
    let role = match value["type"].as_str()? {
        "user" => Role::User,
        "assistant" => Role::Assistant,
        _ => return None,
    };
    let message = &value["message"];
    let text = match &message["content"] {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => {
            let texts = blocks.iter().filter(|block| block["type"] == "text");
            let texts: Vec<&str> = texts.filter_map(|block| block["text"].as_str()).collect();
            texts.join("\n")
        }
        _ => return None,
    };
    // Commands and notices that Claude Code adds start with a tag.
    let text = text.trim();
    if text.is_empty() || text.starts_with('<') {
        return None;
    }
    let at = value["timestamp"].as_str().and_then(|at| at.parse().ok());
    let text = text.chars().take(TEXT_CHARS).collect();
    let id = message["id"].as_str().map(str::to_owned);
    Some((id, Said { role, at, text }))
}

/// What was read of one file: up to `offset`, and its last answer's id.
#[derive(Default)]
struct Read {
    offset: u64,
    answer: Option<String>,
    messages: VecDeque<Said>,
}

impl Read {
    /// Reads the complete lines after `offset`. A line that is still being written waits.
    fn more(&mut self, file: &mut File) -> std::io::Result<()> {
        file.seek(SeekFrom::Start(self.offset))?;
        let mut lines = BufReader::new(file);
        let mut line = String::new();
        while lines.read_line(&mut line)? > 0 && line.ends_with('\n') {
            self.offset += line.len() as u64;
            if let Some((id, said)) = said(&line) {
                self.add(id, said);
            }
            line.clear();
        }
        Ok(())
    }

    /// One answer can span several lines, one block each. Their texts join.
    fn add(&mut self, id: Option<String>, said: Said) {
        let same = id.is_some() && id == self.answer;
        match self.messages.back_mut() {
            Some(last) if same && last.role == Role::Assistant => {
                last.text = format!("{}\n{}", last.text, said.text);
            }
            _ => self.messages.push_back(said),
        }
        self.answer = id;
        if self.messages.len() > KEPT {
            self.messages.pop_front();
        }
    }
}

/// The transcripts read so far.
#[derive(Default)]
pub struct Transcripts {
    known: Mutex<HashMap<PathBuf, Read>>,
}

impl Transcripts {
    /// The last `count` messages of the transcript at `path`, oldest first. A file that
    /// cannot be read gives none.
    pub fn last(&self, path: &Path, count: usize) -> Vec<Said> {
        let mut known = self
            .known
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Ok(mut file) = File::open(path) else {
            known.remove(path);
            return Vec::new();
        };
        let size = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        let read = known.entry(path.to_path_buf()).or_default();
        // A file that is smaller than what was read is another file now.
        if size < read.offset {
            *read = Read::default();
        }
        if size > read.offset && read.more(&mut file).is_err() {
            *read = Read::default();
        }
        let skip = read.messages.len().saturating_sub(count);
        read.messages.iter().skip(skip).cloned().collect()
    }
}
