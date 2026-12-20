//! The local store: one JSON file with the projects and the session list. It is written
//! whole on every change. A file that cannot be read is never written over.

use std::fmt;

use crate::choice::Choice;
use crate::models::Models;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Project, ProjectId, SessionId, Timestamp};

/// The format this code reads and writes. A change that old code cannot read gets a new number.
pub const VERSION: u32 = 5;
/// The oldest format this code still reads. It is saved again as `VERSION`.
const OLDEST: u32 = 1;

/// The content of the store file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub version: u32,
    /// In the order of the tabs.
    pub projects: Vec<Project>,
    /// Oldest first.
    pub sessions: Vec<SavedSession>,
    /// Versions before 5 have none, and get the defaults.
    #[serde(default)]
    pub models: Models,
}

/// Format versions 1 and 2. Version 2 also kept closed sessions, which are dropped now.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedOld {
    #[allow(dead_code)]
    version: u32,
    projects: Vec<Project>,
    sessions: Vec<SavedSession>,
    #[allow(dead_code)]
    closed: Option<serde::de::IgnoredAny>,
}

impl From<SavedOld> for Saved {
    fn from(old: SavedOld) -> Self {
        Self {
            version: VERSION,
            projects: old.projects,
            sessions: old.sessions,
            models: Models::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedSession {
    pub id: SessionId,
    pub project: ProjectId,
    pub name: String,
    pub folder: PathBuf,
    /// In UTC.
    pub created_at: Timestamp,
    /// The id of the Claude Code conversation, for Resume. The hooks of the agent report it.
    pub claude_session_id: Option<String>,
    /// The master agent that started this one. Empty for one that the owner started.
    /// Version 3 has no such field.
    #[serde(default)]
    pub spawned_by: Option<SessionId>,
    #[serde(default, skip_serializing_if = "Choice::is_empty")]
    pub choice: Choice,
}

/// Why a store file cannot be used. Each text is a sentence for the owner.
#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    /// Not JSON, or not the fields of the format.
    Format(String),
    Version(u64),
    /// A session whose project is not in the file. Holds the session's name.
    NoProject(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "The file could not be read: {error}."),
            Self::Format(error) => write!(f, "The file is not in Odyn's format: {error}."),
            Self::Version(version) => write!(
                f,
                "The file has format version {version}, and this Odyn reads only versions {OLDEST} to {VERSION}."
            ),
            Self::NoProject(name) => {
                write!(
                    f,
                    "The agent {name} is in a project that the file does not have."
                )
            }
        }
    }
}

impl std::error::Error for StoreError {}

/// Only the version, so a file of another version is named as that and not as broken.
#[derive(Deserialize)]
struct Header {
    version: u64,
}

fn parse(text: &str) -> Result<Saved, StoreError> {
    let format = |error: serde_json::Error| StoreError::Format(error.to_string());
    let header: Header = serde_json::from_str(text).map_err(format)?;
    let saved: Saved = match header.version {
        1 | 2 => serde_json::from_str::<SavedOld>(text)
            .map_err(format)?
            .into(),
        3..=5 => Saved {
            version: VERSION,
            ..serde_json::from_str(text).map_err(format)?
        },
        other => return Err(StoreError::Version(other)),
    };
    let known = |id| saved.projects.iter().any(|project| project.id == id);
    match saved
        .sessions
        .iter()
        .find(|session| !known(session.project))
    {
        Some(session) => Err(StoreError::NoProject(session.name.clone())),
        None => Ok(saved),
    }
}

/// The store file at a path that the caller chooses. The core does not know the app's folders.
#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the file. A file that does not exist is an empty start, and gives `None`.
    pub fn load(&self) -> Result<Option<Saved>, StoreError> {
        match fs::read_to_string(&self.path) {
            Ok(text) => parse(&text).map(Some),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(StoreError::Io(error)),
        }
    }

    /// Replaces the file in one step: a reader sees the old content or the new, never a part.
    pub fn save(&self, saved: &Saved) -> io::Result<()> {
        let mut text = serde_json::to_string_pretty(saved)?;
        text.push('\n');
        let folder = match self.path.parent() {
            Some(folder) if folder != Path::new("") => folder,
            _ => Path::new("."),
        };
        fs::create_dir_all(folder)?;
        let temp = self.beside(".tmp");
        let written = write_synced(&temp, text.as_bytes());
        if let Err(error) = written.and_then(|()| fs::rename(&temp, &self.path)) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        // The new name survives a power cut only when the folder is on disk too.
        #[cfg(unix)]
        let _ = File::open(folder).and_then(|folder| folder.sync_all());
        Ok(())
    }

    /// Renames the file to `<name>.broken-<UTC time>`, so a new file can take its place.
    /// Gives the new path. The content is not touched.
    pub fn set_aside(&self) -> io::Result<PathBuf> {
        let aside = self.beside(&format!(".broken-{}", Timestamp::now().file_stamp()));
        // A rename would replace a file that was set aside in the same second.
        if aside.exists() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(&self.path, &aside)?;
        Ok(aside)
    }

    /// The path of the store file with `suffix` after its name.
    fn beside(&self, suffix: &str) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(suffix);
        self.path.with_file_name(name)
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
