//! Every session of the app, in the order of creation. Each session has its own PTY.
//! The registry owns the sessions, so it works without the desktop app.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use serde::Serialize;

use crate::pty::{CommandBuilder, Exit, Size};
use crate::{Session, SessionId, Timestamp};

/// Whether the program of a session runs. Finer status comes from hooks, later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunState {
    Running,
    /// The program ended. `code` is empty when a signal ended it.
    Exited {
        code: Option<i32>,
    },
}

/// What the registry knows about one session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionInfo {
    pub id: SessionId,
    /// The folder the program started in.
    pub folder: PathBuf,
    /// When the session was created, in UTC. A restart does not change it.
    pub created_at: Timestamp,
    pub state: RunState,
}

struct Entry {
    info: SessionInfo,
    session: Arc<Session>,
}

type Entries = Mutex<Vec<Entry>>;

/// All sessions. A session that ended by itself stays listed until it is closed.
#[derive(Default)]
pub struct Registry {
    entries: Arc<Entries>,
}

impl Registry {
    /// Starts `command` as a new session. The callbacks are those of `Session::start`.
    pub fn create(
        &self,
        folder: &Path,
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let id = SessionId::generate();
        // The lock is held over the start, so a program that ends at once finds its entry.
        let mut entries = lock(&self.entries);
        let session = Session::start(command, size, on_output, self.record_exit(id, on_exit))?;
        let info = SessionInfo {
            id,
            folder: folder.to_path_buf(),
            created_at: Timestamp::now(),
            state: RunState::Running,
        };
        entries.push(Entry {
            info: info.clone(),
            session: Arc::new(session),
        });
        Ok(info)
    }

    /// Starts `command` in a session whose program has ended. The id stays the same.
    pub fn restart(
        &self,
        id: SessionId,
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let mut entries = lock(&self.entries);
        let entry = entries
            .iter_mut()
            .find(|entry| entry.info.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such session"))?;
        if entry.info.state == RunState::Running {
            return Err(io::Error::other("the session is still running"));
        }
        let session = Session::start(command, size, on_output, self.record_exit(id, on_exit))?;
        entry.session = Arc::new(session);
        entry.info.state = RunState::Running;
        Ok(entry.info.clone())
    }

    /// The sessions, oldest first.
    pub fn list(&self) -> Vec<SessionInfo> {
        let entries = lock(&self.entries);
        entries.iter().map(|entry| entry.info.clone()).collect()
    }

    pub fn info(&self, id: SessionId) -> Option<SessionInfo> {
        self.list().into_iter().find(|info| info.id == id)
    }

    /// The session itself, for input and resize. The registry is not locked while it is used.
    pub fn get(&self, id: SessionId) -> Option<Arc<Session>> {
        let entries = lock(&self.entries);
        let entry = entries.iter().find(|entry| entry.info.id == id)?;
        Some(Arc::clone(&entry.session))
    }

    /// Stops the program of a session, waits for it, and removes the session.
    /// Returns false when there is no such session.
    pub fn close(&self, id: SessionId) -> bool {
        let removed = {
            let mut entries = lock(&self.entries);
            let at = entries.iter().position(|entry| entry.info.id == id);
            at.map(|at| entries.remove(at))
        };
        match removed {
            Some(entry) => {
                let _ = entry.session.stop();
                true
            }
            None => false,
        }
    }

    /// Closes every session.
    pub fn close_all(&self) {
        let removed = std::mem::take(&mut *lock(&self.entries));
        for entry in removed {
            let _ = entry.session.stop();
        }
    }

    /// Wraps `on_exit` so the registry records the exit before the caller hears of it.
    fn record_exit(
        &self,
        id: SessionId,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> impl FnOnce(Exit) + Send + 'static {
        // A weak link: the session's thread must not keep a dropped registry alive.
        let entries: Weak<Entries> = Arc::downgrade(&self.entries);
        move |exit| {
            if let Some(entries) = entries.upgrade() {
                let mut entries = lock(&entries);
                if let Some(entry) = entries.iter_mut().find(|entry| entry.info.id == id) {
                    entry.info.state = RunState::Exited { code: exit.code };
                }
            }
            on_exit(exit);
        }
    }
}

fn lock(entries: &Entries) -> MutexGuard<'_, Vec<Entry>> {
    entries.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_info_travels_as_snake_case_json_with_a_utc_time() {
        let info = SessionInfo {
            id: "019ae8a4-3c00-7000-8000-000000000002".parse().unwrap(),
            folder: "/Users/owner/projects/odyn".into(),
            created_at: "2026-12-04T10:15:00Z".parse().unwrap(),
            state: RunState::Exited { code: Some(3) },
        };
        let json = serde_json::to_value(&info).unwrap();
        let want = serde_json::json!({
            "id": "019ae8a4-3c00-7000-8000-000000000002",
            "folder": "/Users/owner/projects/odyn",
            "created_at": "2026-12-04T10:15:00Z",
            "state": { "type": "exited", "code": 3 },
        });
        assert_eq!(json, want);
        let running = serde_json::to_value(RunState::Running).unwrap();
        assert_eq!(running, serde_json::json!({ "type": "running" }));
    }
}
