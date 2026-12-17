//! A card per agent: what the app already knows about it, for `odyn-cli agent list` and
//! `show`. Nothing here reads what an agent said, apart from its title and prompts.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::choice::Choice;
use crate::conversations::{Conversation, Conversations};
use crate::registry::{Reported, RunState, SessionInfo, SessionKind};
use crate::status::{Report, Status};
use crate::transcript::{self, Said, Transcripts};
use crate::{AttentionReason, Project, ProjectId, Registry, SessionId, Timestamp};

/// The short card of `list`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    pub id: SessionId,
    pub project: String,
    pub name: String,
    /// `running`, `stopped` or `exited` without a program report, else the report's status.
    pub status: String,
    pub tool: Option<String>,
    pub reason: Option<AttentionReason>,
    pub since: Option<Timestamp>,
    pub title: String,
    pub branch: Option<String>,
    /// The master agent that started this one. Empty for one that the owner started.
    pub spawned_by: Option<SessionId>,
    /// The model and effort that the master picked for this agent.
    #[serde(skip_serializing_if = "Choice::is_empty")]
    pub asked: Choice,
}

/// The card of `show`: the short card and the rest.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Full {
    #[serde(flatten)]
    pub card: Card,
    pub project_id: ProjectId,
    pub folder: PathBuf,
    pub created_at: Timestamp,
    pub model: Option<String>,
    pub context: Option<u8>,
    pub first_prompt: String,
    pub last_prompt: String,
    /// Claude Code's id of the conversation.
    pub conversation: Option<String>,
    /// The files that the agent edited, the last edited first.
    pub files: Vec<String>,
}

/// An agent that `search` found: on its card, in its edited files, or in what was said.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    #[serde(flatten)]
    pub card: Card,
    pub files: Vec<String>,
    pub said: Vec<Said>,
}

/// The messages that `search` gives of each agent, the newest.
const SAID: usize = 3;

impl Full {
    pub fn new(
        info: &SessionInfo,
        project: &Project,
        reported: &Reported,
        conversation: Option<&Conversation>,
    ) -> Self {
        let report = reported
            .status
            .as_ref()
            .filter(|_| info.state == RunState::Running);
        let details = reported.details.as_ref();
        let text = |pick: fn(&Conversation) -> &String| conversation.map(pick).cloned();
        let card = Card {
            id: info.id,
            project: project.name.clone(),
            name: info.name.clone(),
            status: status(info.state, report),
            tool: report.and_then(|report| report.tool.clone()),
            reason: report.and_then(|report| report.reason),
            since: report.map(|report| report.since),
            title: text(|c| &c.title).unwrap_or_default(),
            branch: details.and_then(|details| details.branch.clone()),
            spawned_by: info.spawned_by,
            asked: info.choice.clone(),
        };
        Self {
            card,
            project_id: project.id,
            folder: info.folder.clone(),
            created_at: info.created_at,
            model: details.and_then(|details| details.model.clone()),
            context: details.and_then(|details| details.context),
            first_prompt: text(|c| &c.prompt).unwrap_or_default(),
            last_prompt: text(|c| &c.last_prompt).unwrap_or_default(),
            conversation: reported.agent_session_id.clone(),
            files: Vec::new(),
        }
    }
}

fn status(state: RunState, report: Option<&Report>) -> String {
    let word = match (state, report.map(|report| report.status)) {
        (RunState::Running, None) => "running",
        (RunState::Running, Some(Status::Started)) => "started",
        (RunState::Running, Some(Status::Working)) => "working",
        (RunState::Running, Some(Status::Waiting)) => "waiting",
        (RunState::Running, Some(Status::Done)) => "done",
        (RunState::Running, Some(Status::Ended)) => "ended",
        (RunState::Stopped, _) => "stopped",
        (RunState::Exited { .. }, _) => "exited",
    };
    word.into()
}

/// Every agent, oldest first. `config` is Claude Code's folder, for titles and prompts.
pub fn all(
    registry: &Registry,
    conversations: &Conversations,
    transcripts: &Transcripts,
    config: Option<&Path>,
) -> Vec<Full> {
    let projects = registry.projects();
    let agents = registry.list().into_iter();
    let agents = agents.filter(|info| info.kind == SessionKind::Agent);
    agents
        .filter_map(|info| {
            let project = projects.iter().find(|project| project.id == info.project)?;
            let reported = registry.reported(info.id).unwrap_or_default();
            let id = reported.agent_session_id.as_deref();
            let conversation = config
                .zip(id)
                .and_then(|(config, id)| conversations.one(config, &project.folder, id));
            let mut full = Full::new(&info, project, &reported, conversation.as_ref());
            full.files =
                transcript(&full, config).map_or_else(Vec::new, |path| transcripts.files(&path));
            Some(full)
        })
        .collect()
}

fn transcript(full: &Full, config: Option<&Path>) -> Option<PathBuf> {
    let conversation = full.conversation.as_deref()?;
    transcript::path_of(config?, &full.folder, conversation)
}

/// The agents that hold `text`, in any case: on the card, in a file, or in a message.
pub fn search(
    cards: Vec<Full>,
    text: &str,
    transcripts: &Transcripts,
    config: Option<&Path>,
) -> Vec<Hit> {
    let lower = text.to_lowercase();
    let holds = |field: &str| field.to_lowercase().contains(&lower);
    cards
        .into_iter()
        .filter_map(|full| {
            let card = &full.card;
            let fields = [
                &card.name,
                &card.project,
                &card.title,
                &full.first_prompt,
                &full.last_prompt,
            ];
            let on_card = fields
                .into_iter()
                .chain(&card.branch)
                .any(|field| holds(field));
            let files: Vec<String> = full
                .files
                .iter()
                .filter(|file| holds(file))
                .cloned()
                .collect();
            let said = transcript(&full, config)
                .map_or_else(Vec::new, |path| transcripts.search(&path, text, SAID));
            let found = on_card || !files.is_empty() || !said.is_empty();
            let card = full.card;
            found.then_some(Hit { card, files, said })
        })
        .collect()
}

/// Keeps the agents of `project`, named or by id, and with the status `status`.
pub fn filter(cards: Vec<Full>, project: Option<&str>, status: Option<&str>) -> Vec<Full> {
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let in_project = |full: &Full| {
        project.is_none_or(|p| same(p, &full.card.project) || same(p, &full.project_id.to_string()))
    };
    let in_status = |full: &Full| status.is_none_or(|s| same(s, &full.card.status));
    cards
        .into_iter()
        .filter(|full| in_project(full) && in_status(full))
        .collect()
}
