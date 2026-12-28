//! The projects, and every session of the app in the order of creation. Each session
//! has its own PTY. The registry owns them all, so it works without the desktop app.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use serde::Serialize;

use crate::choice::Choice;
use crate::details::{Details, Update};
use crate::launch;
use crate::master;
use crate::models::Models;
use crate::name;
use crate::notice::{Message, PROJECT_ENV, SESSION_ENV};
use crate::pty::{CommandBuilder, Exit, Size};
use crate::socket::ADDRESS_ENV;
use crate::status::{self, Report};
use crate::store::{self, Saved, SavedSession, Store};
use crate::{Event, EventId, EventKind, NoticeError};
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

/// What runs in a session: Claude Code, or a plain shell of the project's terminal panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Agent,
    /// Has no hooks and is never saved, because a shell cannot be resumed.
    Shell,
}

/// What the registry knows about one session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionInfo {
    pub id: SessionId,
    pub project: ProjectId,
    pub kind: SessionKind,
    /// A short name, unique in the project. The owner can change it.
    pub name: String,
    /// The folder the program started in: the folder of the project.
    pub folder: PathBuf,
    /// When the session was created, in UTC. A restart does not change it.
    pub created_at: Timestamp,
    pub state: RunState,
    /// True when Odyn knows the conversation of the session, so a new program can continue it.
    pub resumable: bool,
    /// The master agent that started this one. Empty for one that the owner started.
    pub spawned_by: Option<SessionId>,
    /// The model and thinking level that the master picked. Each start uses them again.
    #[serde(default, skip_serializing_if = "Choice::is_empty")]
    pub choice: Choice,
}

struct Entry {
    info: SessionInfo,
    /// Empty when no program has started since the app did, or since `stop_all`.
    session: Option<Arc<Session>>,
    /// Counts the starts, so the exit of an earlier program is not taken for this one's.
    run: u32,
    /// What the hooks of the agent reported. Empty until the first hook.
    reported: Reported,
}

/// The newest report of a session's agent. Only `agent_session_id` is saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reported {
    pub last_event: Option<Event>,
    /// The agent's own id of its conversation, from the newest hook that had one. It
    /// stays when the program ends or starts again, and after a restart of the app.
    pub agent_session_id: Option<String>,
    /// The status that the events add up to. Only a session with a program has one.
    pub status: Option<Report>,
    /// The folder inside the project, the model and the context use, from the status line.
    pub details: Option<Details>,
}

/// Why the projects and sessions are not saved now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoreProblem {
    /// For the owner.
    pub sentence: String,
    /// The store file is there but cannot be read. Nothing is saved until it is set aside.
    pub unreadable: bool,
}

type Watcher = Box<dyn Fn(Option<&StoreProblem>) + Send>;
type StatusWatcher = Box<dyn Fn(SessionId, Option<&Report>) + Send>;
type DetailsWatcher = Box<dyn Fn(SessionId, Option<&Details>) + Send>;
type ResumeWatcher = Box<dyn Fn(SessionId, bool) + Send>;

#[derive(Default)]
struct Inner {
    projects: Projects,
    entries: Vec<Entry>,
    /// Where every change is saved. Without it nothing is saved, as in most tests.
    store: Option<Store>,
    problem: Option<StoreProblem>,
    watcher: Option<Watcher>,
    status_watcher: Option<StatusWatcher>,
    details_watcher: Option<DetailsWatcher>,
    resume_watcher: Option<ResumeWatcher>,
    /// The built-in project of the master agent.
    master: Option<ProjectId>,
    models: Models,
}

/// One lock for projects and sessions, so a rule about both sees one state.
type Shared = Mutex<Inner>;

/// All projects and sessions. An agent that ended or was stopped stays listed until it is removed.
#[derive(Default)]
pub struct Registry {
    inner: Arc<Shared>,
}

impl Registry {
    /// The projects and sessions of the store file, with every session stopped. Each
    /// change is saved to the file. A file that cannot be read is left as it is.
    pub fn open(store: Store) -> Self {
        let mut inner = Inner::default();
        match store.load() {
            Ok(Some(saved)) => inner.restore(saved),
            Ok(None) => {}
            Err(error) => inner.problem = Some(unreadable(&store, &error)),
        }
        inner.store = Some(store);
        Self {
            inner: Arc::new(Mutex::new(inner)),
        }
    }

    pub fn store_problem(&self) -> Option<StoreProblem> {
        lock(&self.inner).problem.clone()
    }

    /// Calls `watcher` when the store problem changes: a new one, or `None` when it is over.
    pub fn watch_store(&self, watcher: impl Fn(Option<&StoreProblem>) + Send + 'static) {
        lock(&self.inner).watcher = Some(Box::new(watcher));
    }

    /// Calls `watcher` with each new status of a session, and with `None` when it is cleared.
    pub fn watch_status(&self, watcher: impl Fn(SessionId, Option<&Report>) + Send + 'static) {
        lock(&self.inner).status_watcher = Some(Box::new(watcher));
    }

    /// Calls `watcher` with the new details of a session, and with `None` when they are cleared.
    pub fn watch_details(&self, watcher: impl Fn(SessionId, Option<&Details>) + Send + 'static) {
        lock(&self.inner).details_watcher = Some(Box::new(watcher));
    }

    /// Calls `watcher` when a session becomes resumable: its conversation is known now.
    pub fn watch_resumable(&self, watcher: impl Fn(SessionId, bool) + Send + 'static) {
        lock(&self.inner).resume_watcher = Some(Box::new(watcher));
    }

    /// Renames a store file that cannot be read, and saves what Odyn holds now in its
    /// place. Gives the new path of the old file.
    pub fn set_store_aside(&self) -> io::Result<PathBuf> {
        let mut inner = lock(&self.inner);
        let store = match (&inner.store, &inner.problem) {
            (Some(store), Some(problem)) if problem.unreadable => store,
            _ => return Err(io::Error::other("The store file is not broken.")),
        };
        let aside = store.set_aside()?;
        inner.set_problem(None);
        inner.save();
        Ok(aside)
    }

    /// Adds `folder` as a project. See `Projects::add`.
    pub fn add_project(&self, folder: &Path) -> Project {
        let mut inner = lock(&self.inner);
        let project = inner.projects.add(folder);
        inner.save();
        project
    }

    /// The projects, in the order of their tabs.
    pub fn projects(&self) -> Vec<Project> {
        lock(&self.inner).projects.list().to_vec()
    }

    pub fn project(&self, id: ProjectId) -> Option<Project> {
        lock(&self.inner).projects.get(id).cloned()
    }

    /// Makes `folder` the Master project, in the first tab, named "Master" if that is free.
    pub fn pin_master(&self, folder: &Path) -> Project {
        let mut inner = lock(&self.inner);
        let added = inner.projects.add(folder);
        let project = inner
            .projects
            .rename(added.id, master::NAME)
            .unwrap_or(added);
        inner.projects.pin(project.id);
        inner.master = Some(project.id);
        inner.orchestrator(&project);
        inner.save();
        project
    }

    /// The owner's models and efforts.
    pub fn models(&self) -> Models {
        lock(&self.inner).models.clone()
    }

    /// Saves the owner's models and efforts. The master starts with its own at its next start.
    pub fn set_models(&self, models: &Models) -> Result<Models, String> {
        let models = models.checked()?;
        let mut inner = lock(&self.inner);
        inner.models = models.clone();
        let choice = models.master.choice();
        let master = inner.master;
        let here = |entry: &&mut Entry| Some(entry.info.project) == master && entry.is_agent();
        if let Some(entry) = inner.entries.iter_mut().find(here) {
            entry.info.choice = choice;
        }
        inner.save();
        Ok(models)
    }

    pub fn master_project(&self) -> Option<ProjectId> {
        lock(&self.inner).master
    }

    /// The master agent: the agent of the Master project.
    pub fn master(&self) -> Option<SessionId> {
        let inner = lock(&self.inner);
        let project = inner.master?;
        let mut agents = inner.entries.iter().filter(|e| e.is_agent());
        agents
            .find(|entry| entry.info.project == project)
            .map(|entry| entry.info.id)
    }

    /// Refuses a second agent in the Master project.
    pub fn may_add_agent(&self, project: ProjectId) -> Result<(), Refused> {
        lock(&self.inner).may_add_agent(project)
    }

    pub fn rename_project(&self, id: ProjectId, name: &str) -> Result<Project, Refused> {
        let mut inner = lock(&self.inner);
        if inner.master == Some(id) {
            return Err(Refused::Pinned);
        }
        let renamed = inner.projects.rename(id, name)?;
        inner.save();
        Ok(renamed)
    }

    /// Removes a project. A project with agents is refused, unless `close_sessions` is
    /// set. Its sessions are closed first, shells too. The folder on disk is not touched.
    pub fn remove_project(&self, id: ProjectId, close_sessions: bool) -> Result<Project, Refused> {
        let (project, closed) = {
            let mut inner = lock(&self.inner);
            if inner.master == Some(id) {
                return Err(Refused::Pinned);
            }
            let agent = |entry: &&Entry| entry.info.project == id && entry.is_agent();
            let count = inner.entries.iter().filter(agent).count();
            if count > 0 && !close_sessions && inner.projects.get(id).is_some() {
                return Err(Refused::HasSessions(count));
            }
            let project = inner.projects.remove(id).ok_or(Refused::NoSuchProject)?;
            let all = std::mem::take(&mut inner.entries);
            let (closed, kept): (Vec<_>, Vec<_>) =
                all.into_iter().partition(|entry| entry.info.project == id);
            inner.entries = kept;
            inner.save();
            (project, closed)
        };
        // Stopping waits for each program, so the lock is free by now.
        closed.into_iter().for_each(Entry::stop);
        Ok(project)
    }

    /// Starts `command` as a new agent of `project`, named "Untitled" until it has a title.
    /// The callbacks are those of `Session::start`.
    pub fn create(
        &self,
        project: ProjectId,
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let kind = SessionKind::Agent;
        self.start(project, kind, None, command, size, on_output, on_exit)
    }

    /// Starts `command` as a new agent of `project` that the master agent `master` asked for.
    #[allow(clippy::too_many_arguments)]
    pub fn create_child(
        &self,
        project: ProjectId,
        master: SessionId,
        choice: Choice,
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let (kind, by) = (SessionKind::Agent, Some(master));
        let info = self.start(project, kind, by, command, size, on_output, on_exit)?;
        let mut inner = lock(&self.inner);
        let Some(entry) = inner
            .entries
            .iter_mut()
            .find(|entry| entry.info.id == info.id)
        else {
            return Ok(info);
        };
        entry.info.choice = choice;
        let info = entry.info.clone();
        inner.save();
        Ok(info)
    }

    /// Starts `command` as a new shell of `project`, named "tty1", "tty2".
    pub fn create_shell(
        &self,
        project: ProjectId,
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let kind = SessionKind::Shell;
        self.start(project, kind, None, command, size, on_output, on_exit)
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &self,
        project: ProjectId,
        kind: SessionKind,
        spawned_by: Option<SessionId>,
        mut command: CommandBuilder,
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
        if kind == SessionKind::Agent
            && let Err(refused) = inner.may_add_agent(project)
        {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, refused));
        }
        let taken = inner.names_in(project, kind, None);
        let name = match kind {
            SessionKind::Agent => name::for_session(&taken),
            SessionKind::Shell => name::for_shell(&taken),
        };
        match kind {
            SessionKind::Agent => link(&mut command, id, project),
            SessionKind::Shell => unlink(&mut command),
        }
        let on_exit = self.record_exit(id, 0, on_exit);
        let session = Session::start(command, size, on_output, on_exit)?;
        let info = SessionInfo {
            id,
            project,
            kind,
            name,
            folder,
            created_at: Timestamp::now(),
            state: RunState::Running,
            resumable: false,
            spawned_by,
            choice: Choice::default(),
        };
        inner.entries.push(Entry {
            info: info.clone(),
            session: Some(Arc::new(session)),
            run: 0,
            reported: Reported::default(),
        });
        inner.save();
        Ok(info)
    }

    /// Starts `command` in a session with no running program. The id and the name stay the same.
    pub fn restart(
        &self,
        id: SessionId,
        mut command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<SessionInfo> {
        let mut inner = lock(&self.inner);
        let found = inner.entries.iter().position(|entry| entry.info.id == id);
        let at = found.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such session"))?;
        let entry = &mut inner.entries[at];
        if entry.info.state == RunState::Running {
            return Err(io::Error::other("the session is still running"));
        }
        if entry.info.kind == SessionKind::Shell {
            return Err(io::Error::other("a terminal does not start again"));
        }
        entry.run += 1;
        link(&mut command, id, entry.info.project);
        let on_exit = self.record_exit(id, entry.run, on_exit);
        entry.session = Some(Arc::new(Session::start(command, size, on_output, on_exit)?));
        entry.info.state = RunState::Running;
        // What the earlier program reported says nothing about the new one. Its
        // conversation stays known, until a hook of the new program names another.
        entry.reported.last_event = None;
        inner.set_status(at, None);
        inner.set_details(at, None);
        Ok(inner.entries[at].info.clone())
    }

    /// Gives the session another name. A name of another session in its project is refused.
    pub fn rename_session(&self, id: SessionId, name: &str) -> Result<SessionInfo, Refused> {
        let mut inner = lock(&self.inner);
        let found = inner.entries.iter().position(|entry| entry.info.id == id);
        let at = found.ok_or(Refused::NoSuchSession)?;
        let info = &inner.entries[at].info;
        if inner.is_orchestrator(info) {
            return Err(Refused::Orchestrator);
        }
        let taken = inner.names_in(info.project, info.kind, Some(id));
        let name = name::checked(name, &taken)?;
        inner.entries[at].info.name = name;
        inner.save();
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

    /// Takes one message of `odyn notify` or `odyn statusline` and records it on the
    /// session. A message that is broken, or for no session, changes nothing.
    pub fn notify(&self, message: &[u8]) -> Result<(), NoticeError> {
        let notice = match Message::parse(message)? {
            Message::Status(notice) => notice,
            Message::Details(update) => return lock(&self.inner).update_details(update),
        };
        let id = notice.event.session;
        let mut inner = lock(&self.inner);
        let found = inner.entries.iter().position(|entry| entry.info.id == id);
        let at = found.ok_or(NoticeError::NoSuchSession(id))?;
        let entry = &mut inner.entries[at];
        if let EventKind::SessionStarted { project, .. } = &notice.event.kind
            && *project != entry.info.project
        {
            return Err(NoticeError::WrongProject);
        }
        let known = &mut entry.reported.agent_session_id;
        // The newest id wins: a cleared or compacted conversation can get a new one.
        let named = notice
            .agent_session_id
            .filter(|id| launch::is_conversation_id(id));
        let renamed = named.is_some() && *known != named;
        if renamed {
            *known = named;
        }
        let running = entry.info.state == RunState::Running;
        let next = status::after(entry.reported.status.as_ref(), &notice.event);
        entry.reported.last_event = Some(notice.event);
        // A hook of a program that Odyn has stopped can still arrive. It gives no status.
        if let Some(next) = next.filter(|_| running) {
            inner.set_status(at, Some(next));
        }
        if renamed {
            inner.set_resumable(at);
            inner.save();
        }
        Ok(())
    }

    /// Tells the registry that Odyn sent `keys` to the session. Some keys change the
    /// status, and no hook reports that. See `status::after_keys`.
    pub fn keys_sent(&self, id: SessionId, keys: &[u8]) {
        let mut inner = lock(&self.inner);
        let Some(at) = inner.entries.iter().position(|entry| entry.info.id == id) else {
            return;
        };
        let entry = &inner.entries[at];
        let now = entry.reported.status.as_ref();
        let running = entry.info.state == RunState::Running;
        let next = now.and_then(|now| status::after_keys(now, keys, Timestamp::now()));
        if let Some(next) = next.filter(|_| running) {
            inner.set_status(at, Some(next));
        }
    }

    /// What the hooks of a session's agent reported last.
    pub fn reported(&self, id: SessionId) -> Option<Reported> {
        let inner = lock(&self.inner);
        let entry = inner.entries.iter().find(|entry| entry.info.id == id)?;
        Some(entry.reported.clone())
    }

    /// Stops the program of a session, waits for it, and removes the session. Its
    /// conversation stays in Claude Code. False: no such session.
    pub fn close(&self, id: SessionId) -> bool {
        let removed = {
            let mut inner = lock(&self.inner);
            let at = inner.entries.iter().position(|entry| entry.info.id == id);
            let at = at.filter(|at| !inner.is_orchestrator(&inner.entries[*at].info));
            let removed = at.map(|at| inner.entries.remove(at));
            if removed.is_some() {
                inner.save();
            }
            removed
        };
        removed.map(Entry::stop).is_some()
    }

    /// Stops the program of an agent and keeps the agent, stopped, with its id, name and
    /// conversation. False: no such agent, or it has no program since `stop` or the app's start.
    pub fn stop(&self, id: SessionId) -> bool {
        let session = {
            let mut inner = lock(&self.inner);
            let found = inner.entries.iter().position(|entry| entry.info.id == id);
            let Some(at) = found.filter(|at| inner.entries[*at].is_agent()) else {
                return false;
            };
            let entry = &mut inner.entries[at];
            // The exit of the stopped program is not recorded on a later start.
            entry.run += 1;
            entry.info.state = RunState::Stopped;
            let session = entry.session.take();
            inner.set_status(at, None);
            session
        };
        session.is_some_and(|session| session.stop().is_ok())
    }

    /// Stops every program and waits for it. The agents stay listed, as stopped, and
    /// the shells are removed.
    pub fn stop_all(&self) {
        let mut stopped = Vec::new();
        let mut inner = lock(&self.inner);
        let shells = inner.entries.extract_if(.., |entry| !entry.is_agent());
        stopped.extend(shells.filter_map(|entry| entry.session));
        for entry in &mut inner.entries {
            entry.run += 1;
            entry.info.state = RunState::Stopped;
            entry.reported.status = None;
            stopped.extend(entry.session.take());
        }
        drop(inner);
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
                lock(&inner).exited(id, run, exit);
            }
            on_exit(exit);
        }
    }
}

impl Entry {
    /// A session of the store file. No program runs in it.
    fn stopped(session: SavedSession) -> Self {
        let info = SessionInfo {
            id: session.id,
            project: session.project,
            kind: SessionKind::Agent,
            name: session.name,
            folder: session.folder,
            created_at: session.created_at,
            state: RunState::Stopped,
            resumable: session.claude_session_id.is_some(),
            spawned_by: session.spawned_by,
            choice: session.choice,
        };
        let reported = Reported {
            agent_session_id: session.claude_session_id,
            ..Reported::default()
        };
        Self {
            info,
            session: None,
            run: 0,
            reported,
        }
    }

    /// What the store file keeps of the session.
    fn saved(&self) -> SavedSession {
        SavedSession {
            id: self.info.id,
            project: self.info.project,
            name: self.info.name.clone(),
            folder: self.info.folder.clone(),
            created_at: self.info.created_at,
            claude_session_id: self.reported.agent_session_id.clone(),
            spawned_by: self.info.spawned_by,
            choice: self.info.choice.clone(),
        }
    }

    fn is_agent(&self) -> bool {
        self.info.kind == SessionKind::Agent
    }

    fn stop(self) {
        if let Some(session) = self.session {
            let _ = session.stop();
        }
    }
}

fn unreadable(store: &Store, error: &store::StoreError) -> StoreProblem {
    let path = store.path().display();
    let sentence = format!(
        "Odyn cannot read its saved projects and agents. {error} The file is {path}. \
         Odyn does not change it, and nothing is saved now. Fix the file and start Odyn \
         again, or set the file aside: Odyn then saves to a new file."
    );
    let unreadable = true;
    StoreProblem {
        sentence,
        unreadable,
    }
}

/// Sets the variables that link the hooks of the program to its session.
fn link(command: &mut CommandBuilder, id: SessionId, project: ProjectId) {
    command.env(SESSION_ENV, id.to_string());
    command.env(PROJECT_ENV, project.to_string());
}

/// Removes the variables a shell can inherit when Odyn itself runs inside an agent of Odyn.
fn unlink(command: &mut CommandBuilder) {
    for name in [SESSION_ENV, PROJECT_ENV, ADDRESS_ENV] {
        command.env_remove(name);
    }
}

impl Inner {
    fn is_orchestrator(&self, info: &SessionInfo) -> bool {
        Some(info.project) == self.master && info.kind == SessionKind::Agent
    }

    /// Gives the Master project its one agent, stopped, named "Orchestrator".
    fn orchestrator(&mut self, project: &Project) {
        let here = |entry: &Entry| entry.info.project == project.id && entry.is_agent();
        let choice = self.models.master.choice();
        if let Some(entry) = self.entries.iter_mut().find(|entry| here(entry)) {
            entry.info.name = master::ORCHESTRATOR.into();
            entry.info.choice = choice;
            return;
        }
        self.entries.push(Entry::stopped(SavedSession {
            id: SessionId::generate(),
            project: project.id,
            name: master::ORCHESTRATOR.into(),
            folder: project.folder.clone(),
            created_at: Timestamp::now(),
            claude_session_id: None,
            spawned_by: None,
            choice,
        }));
    }

    fn may_add_agent(&self, project: ProjectId) -> Result<(), Refused> {
        let here = |entry: &Entry| entry.info.project == project && entry.is_agent();
        if self.master == Some(project) && self.entries.iter().any(here) {
            Err(Refused::OneMaster)
        } else {
            Ok(())
        }
    }

    /// Records the exit of run `run` of a session. An exit with no `SessionEnd` hook
    /// before it gives the status "ended" too.
    fn exited(&mut self, id: SessionId, run: u32, exit: Exit) {
        let found = self.entries.iter().position(|entry| entry.info.id == id);
        let Some(at) = found.filter(|at| self.entries[*at].run == run) else {
            return;
        };
        self.entries[at].info.state = RunState::Exited { code: exit.code };
        let event = Event {
            id: EventId::generate(),
            session: id,
            at: Timestamp::now(),
            kind: EventKind::ProcessExited { code: exit.code },
        };
        let next = status::after(self.entries[at].reported.status.as_ref(), &event);
        if next.is_some() {
            self.set_status(at, next);
        }
    }

    /// Sets the status of the session at `at` and tells the watcher, if it changed.
    fn set_status(&mut self, at: usize, status: Option<Report>) {
        let entry = &mut self.entries[at];
        if entry.reported.status == status {
            return;
        }
        entry.reported.status = status;
        if let Some(watcher) = &self.status_watcher {
            watcher(entry.info.id, entry.reported.status.as_ref());
        }
    }

    /// Marks the session at `at` as resumable and tells the watcher, if that is new.
    fn set_resumable(&mut self, at: usize) {
        let info = &mut self.entries[at].info;
        if std::mem::replace(&mut info.resumable, true) {
            return;
        }
        if let Some(watcher) = &self.resume_watcher {
            watcher(info.id, true);
        }
    }

    /// Records the details of a session, with the folder as a path inside its project.
    fn update_details(&mut self, update: Update) -> Result<(), NoticeError> {
        let id = update.session;
        let found = self.entries.iter().position(|entry| entry.info.id == id);
        let at = found.ok_or(NoticeError::NoSuchSession(id))?;
        let info = &self.entries[at].info;
        // A late status line of a program that has ended says nothing about the next one.
        if info.state == RunState::Running {
            let details = update.details.inside(&info.folder);
            self.set_details(at, Some(details));
        }
        Ok(())
    }

    /// Sets the details of the session at `at` and tells the watcher, if they changed.
    fn set_details(&mut self, at: usize, details: Option<Details>) {
        let entry = &mut self.entries[at];
        if entry.reported.details == details {
            return;
        }
        entry.reported.details = details;
        if let Some(watcher) = &self.details_watcher {
            watcher(entry.info.id, entry.reported.details.as_ref());
        }
    }

    fn restore(&mut self, saved: Saved) {
        self.projects = Projects::from(saved.projects);
        self.models = saved.models.checked().unwrap_or_default();
        self.entries = saved.sessions.into_iter().map(Entry::stopped).collect();
    }

    /// Writes the projects and the session list to the store file, if there is one.
    fn save(&mut self) {
        let unreadable = self
            .problem
            .as_ref()
            .is_some_and(|problem| problem.unreadable);
        let Some(store) = self.store.as_ref().filter(|_| !unreadable) else {
            return;
        };
        let agents = self.entries.iter().filter(|entry| entry.is_agent());
        let saved = Saved {
            version: store::VERSION,
            projects: self.projects.list().to_vec(),
            sessions: agents.map(Entry::saved).collect(),
            models: self.models.clone(),
        };
        let failed = store.save(&saved).err().map(|error| StoreProblem {
            sentence: format!(
                "Odyn could not save your projects and agents: {error}. The file is {}. \
                 The next change is saved again when the cause is gone.",
                store.path().display()
            ),
            unreadable: false,
        });
        self.set_problem(failed);
    }

    fn set_problem(&mut self, problem: Option<StoreProblem>) {
        if problem == self.problem {
            return;
        }
        self.problem = problem;
        if let Some(watcher) = &self.watcher {
            watcher(self.problem.as_ref());
        }
    }

    /// The names of a project's sessions of one kind, without the name of session `except`.
    fn names_in(
        &self,
        project: ProjectId,
        kind: SessionKind,
        except: Option<SessionId>,
    ) -> Vec<&str> {
        let infos = self.entries.iter().map(|entry| &entry.info);
        let mine = |info: &&SessionInfo| info.project == project && info.kind == kind;
        let others = infos.filter(mine).filter(|info| Some(info.id) != except);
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
            kind: SessionKind::Agent,
            name: "ash".into(),
            folder: "/Users/owner/projects/odyn".into(),
            created_at: "2026-12-04T10:15:00Z".parse().unwrap(),
            state: RunState::Exited { code: Some(3) },
            resumable: true,
            spawned_by: None,
            choice: Choice::default(),
        };
        let json = serde_json::to_value(&info).unwrap();
        let want = serde_json::json!({
            "id": "019ae8a4-3c00-7000-8000-000000000002",
            "project": "019ae8a4-3c00-7000-8000-000000000003",
            "kind": "agent",
            "name": "ash",
            "folder": "/Users/owner/projects/odyn",
            "created_at": "2026-12-04T10:15:00Z",
            "state": { "type": "exited", "code": 3 },
            "resumable": true,
            "spawned_by": null,
        });
        assert_eq!(json, want);
        let running = serde_json::to_value(RunState::Running).unwrap();
        assert_eq!(running, serde_json::json!({ "type": "running" }));
        let stopped = serde_json::to_value(RunState::Stopped).unwrap();
        assert_eq!(stopped, serde_json::json!({ "type": "stopped" }));
    }
}
