//! The projects, and every session of the app in the order of creation. Each session
//! has its own PTY. The registry owns them all, so it works without the desktop app.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use serde::Serialize;

use crate::name;
use crate::pty::{CommandBuilder, Exit, Size};
use crate::{Project, ProjectId, Projects, Refused, Session, SessionId, Timestamp};

/// Whether the program of a session runs. Finer status comes from hooks, later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunState {
    Running,
    /// Nothing runs, and nothing has ended by itself: Odyn stopped the program or never started it.
    Stopped,
    /// The program ended. `code` is empty when a signal ended it.
    Exited {
        code: Option<i32>,
    },
}

/// What the registry knows about one session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionInfo {
    pub id: SessionId,
    pub project: ProjectId,
    /// A short name, unique in the project. The owner can change it.
    pub name: String,
    /// The folder the program started in: the folder of the project.
    pub folder: PathBuf,
    /// When the session was created, in UTC. A restart does not change it.
    pub created_at: Timestamp,
    pub state: RunState,
}

struct Entry {
    info: SessionInfo,
    /// Empty when no program has started since the app did, or since `stop_all`.
    session: Option<Arc<Session>>,
    /// Counts the starts, so the exit of an earlier program is not taken for this one's.
    run: u32,
}

#[derive(Default)]
struct Inner {
    projects: Projects,
    entries: Vec<Entry>,
}

/// One lock for projects and sessions, so a rule about both sees one state.
type Shared = Mutex<Inner>;

/// All projects and sessions. A session that ended by itself stays listed until it is closed.
#[derive(Default)]
pub struct Registry {
    inner: Arc<Shared>,
}

impl Registry {
    /// Adds `folder` as a project. See `Projects::add`.
    pub fn add_project(&self, folder: &Path) -> Project {
        lock(&self.inner).projects.add(folder)
    }

    /// The projects, in the order of their tabs.
    pub fn projects(&self) -> Vec<Project> {
        lock(&self.inner).projects.list().to_vec()
    }

    pub fn project(&self, id: ProjectId) -> Option<Project> {
        lock(&self.inner).projects.get(id).cloned()
    }

    pub fn rename_project(&self, id: ProjectId, name: &str) -> Result<Project, Refused> {
        lock(&self.inner).projects.rename(id, name)
    }

    /// Removes a project. A project with sessions is refused, unless `close_sessions`
    /// is set: then its sessions are closed first. The folder on disk is not touched.
    pub fn remove_project(&self, id: ProjectId, close_sessions: bool) -> Result<Project, Refused> {
        let (project, closed) = {
            let mut inner = lock(&self.inner);
            let count = inner.names_in(id, None).len();
            if count > 0 && !close_sessions && inner.projects.get(id).is_some() {
                return Err(Refused::HasSessions(count));
            }
            let project = inner.projects.remove(id).ok_or(Refused::NoSuchProject)?;
            let all = std::mem::take(&mut inner.entries);
            let (closed, kept): (Vec<_>, Vec<_>) =
                all.into_iter().partition(|entry| entry.info.project == id);
            inner.entries = kept;
            (project, closed)
        };
        // Stopping waits for each program, so the lock is free by now.
        closed.into_iter().for_each(Entry::stop);
        Ok(project)
    }

    /// Starts `command` as a new session of `project`, with the next free tree name.
    /// The callbacks are those of `Session::start`.
    pub fn create(
        &self,
        project: ProjectId,
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let id = SessionId::generate();
        // The lock is held over the start, so a program that ends at once finds its entry.
        let mut inner = lock(&self.inner);
        let folder = match inner.projects.get(project) {
            Some(project) => project.folder.clone(),
            None => {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    Refused::NoSuchProject,
                ));
            }
        };
        let name = name::for_session(&inner.names_in(project, None));
        let on_exit = self.record_exit(id, 0, on_exit);
        let session = Session::start(command, size, on_output, on_exit)?;
        let info = SessionInfo {
            id,
            project,
            name,
            folder,
            created_at: Timestamp::now(),
            state: RunState::Running,
        };
        inner.entries.push(Entry {
            info: info.clone(),
            session: Some(Arc::new(session)),
            run: 0,
        });
        Ok(info)
    }

    /// Starts `command` in a session with no running program. The id and the name stay the same.
    pub fn restart(
        &self,
        id: SessionId,
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let mut inner = lock(&self.inner);
        let entry = inner.entries.iter_mut().find(|entry| entry.info.id == id);
        let entry =
            entry.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such session"))?;
        if entry.info.state == RunState::Running {
            return Err(io::Error::other("the session is still running"));
        }
        entry.run += 1;
        let on_exit = self.record_exit(id, entry.run, on_exit);
        entry.session = Some(Arc::new(Session::start(command, size, on_output, on_exit)?));
        entry.info.state = RunState::Running;
        Ok(entry.info.clone())
    }

    /// Gives the session another name. A name of another session in its project is refused.
    pub fn rename_session(&self, id: SessionId, name: &str) -> Result<SessionInfo, Refused> {
        let mut inner = lock(&self.inner);
        let found = inner.entries.iter().position(|entry| entry.info.id == id);
        let at = found.ok_or(Refused::NoSuchSession)?;
        let project = inner.entries[at].info.project;
        let name = name::checked(name, &inner.names_in(project, Some(id)))?;
        inner.entries[at].info.name = name;
        Ok(inner.entries[at].info.clone())
    }

    /// The sessions, oldest first.
    pub fn list(&self) -> Vec<SessionInfo> {
        let inner = lock(&self.inner);
        inner
            .entries
            .iter()
            .map(|entry| entry.info.clone())
            .collect()
    }

    pub fn info(&self, id: SessionId) -> Option<SessionInfo> {
        self.list().into_iter().find(|info| info.id == id)
    }

    /// The session itself, for input and resize. The registry is not locked while it is used.
    pub fn get(&self, id: SessionId) -> Option<Arc<Session>> {
        let inner = lock(&self.inner);
        let entry = inner.entries.iter().find(|entry| entry.info.id == id)?;
        entry.session.clone()
    }

    /// Stops the program of a session, waits for it, and removes the session.
    /// Returns false when there is no such session.
    pub fn close(&self, id: SessionId) -> bool {
        let removed = {
            let entries = &mut lock(&self.inner).entries;
            let at = entries.iter().position(|entry| entry.info.id == id);
            at.map(|at| entries.remove(at))
        };
        removed.map(Entry::stop).is_some()
    }

    /// Stops every program and waits for it. The sessions stay listed, as stopped.
    pub fn stop_all(&self) {
        let mut stopped = Vec::new();
        for entry in &mut lock(&self.inner).entries {
            entry.run += 1;
            entry.info.state = RunState::Stopped;
            stopped.extend(entry.session.take());
        }
        // Stopping waits for each program, so the lock is free by now.
        for session in stopped {
            let _ = session.stop();
        }
    }

    /// Wraps `on_exit` so the registry records the exit before the caller hears of it.
    fn record_exit(
        &self,
        id: SessionId,
        run: u32,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> impl FnOnce(Exit) + Send + 'static {
        // A weak link: the session's thread must not keep a dropped registry alive.
        let inner: Weak<Shared> = Arc::downgrade(&self.inner);
        move |exit| {
            if let Some(inner) = inner.upgrade() {
                let entries = &mut lock(&inner).entries;
                let entry = entries.iter_mut().find(|entry| entry.info.id == id);
                if let Some(entry) = entry.filter(|entry| entry.run == run) {
                    entry.info.state = RunState::Exited { code: exit.code };
                }
            }
            on_exit(exit);
        }
    }
}

impl Entry {
    fn stop(self) {
        if let Some(session) = self.session {
            let _ = session.stop();
        }
    }
}

impl Inner {
    /// The session names of a project, without the name of session `except`.
    fn names_in(&self, project: ProjectId, except: Option<SessionId>) -> Vec<&str> {
        let infos = self.entries.iter().map(|entry| &entry.info);
        let others = infos.filter(|info| info.project == project && Some(info.id) != except);
        others.map(|info| info.name.as_str()).collect()
    }
}

fn lock(inner: &Shared) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_holds_the_projects_in_tab_order() {
        let registry = Registry::default();
        let odyn = registry.add_project(Path::new("/code/odyn"));
        let tablo = registry.add_project(Path::new("/code/tablo"));
        assert_eq!(registry.add_project(Path::new("/code/odyn")), odyn);

        let renamed = registry.rename_project(tablo.id, "Tablo app").unwrap();
        assert_eq!(registry.projects(), [odyn.clone(), renamed.clone()]);
        assert_eq!(registry.project(tablo.id), Some(renamed));
        assert!(registry.rename_project(odyn.id, "tablo APP").is_err());
        registry.stop_all();
        assert_eq!(registry.projects().len(), 2);
    }

    #[test]
    fn session_info_travels_as_snake_case_json_with_a_utc_time() {
        let info = SessionInfo {
            id: "019ae8a4-3c00-7000-8000-000000000002".parse().unwrap(),
            project: "019ae8a4-3c00-7000-8000-000000000003".parse().unwrap(),
            name: "ash".into(),
            folder: "/Users/owner/projects/odyn".into(),
            created_at: "2026-12-04T10:15:00Z".parse().unwrap(),
            state: RunState::Exited { code: Some(3) },
        };
        let json = serde_json::to_value(&info).unwrap();
        let want = serde_json::json!({
            "id": "019ae8a4-3c00-7000-8000-000000000002",
            "project": "019ae8a4-3c00-7000-8000-000000000003",
            "name": "ash",
            "folder": "/Users/owner/projects/odyn",
            "created_at": "2026-12-04T10:15:00Z",
            "state": { "type": "exited", "code": 3 },
        });
        assert_eq!(json, want);
        let running = serde_json::to_value(RunState::Running).unwrap();
        assert_eq!(running, serde_json::json!({ "type": "running" }));
        let stopped = serde_json::to_value(RunState::Stopped).unwrap();
        assert_eq!(stopped, serde_json::json!({ "type": "stopped" }));
    }
}
