//! Status events. They describe what a session is doing, never what it says.
//! Agent hooks report most of them. The core produces the rest.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{EventId, ProjectId, SessionId, Timestamp};

/// One thing that happened in one session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// The unique id of this event.
    pub id: EventId,
    /// The session the event belongs to. A session is one terminal pane.
    pub session: SessionId,
    /// When the event happened, in UTC.
    pub at: Timestamp,
    /// What happened.
    pub kind: EventKind,
}

/// What happened. In JSON, the `type` field names the variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    /// The agent started in its pane. From the `SessionStart` hook.
    SessionStarted {
        /// The project the session works on.
        project: ProjectId,
        /// The directory the agent started in.
        cwd: PathBuf,
        /// The agent program, for example `claude`.
        agent_kind: String,
        /// The agent's own session id, used to resume it after a restart.
        agent_session_id: Option<String>,
    },
    /// The owner sent a prompt. From the `UserPromptSubmit` hook.
    PromptSubmitted { source: InputSource },
    /// The agent started a tool. From the `PreToolUse` hook.
    ToolStarted { name: String },
    /// A tool finished, with or without success. From the `PostToolUse` hook.
    ToolFinished { name: String, ok: bool },
    /// The session needs the owner. From the `Notification` hook.
    NeedsAttention { reason: AttentionReason },
    /// The owner dealt with the last `NeedsAttention`. The core produces it
    /// when the next prompt or tool event arrives.
    AttentionCleared,
    /// The agent finished its turn and waits for the owner. From the `Stop` hook.
    TurnEnded,
    /// The session moved to a new status. The core derives it from other events.
    StatusChanged { status: SessionStatus },
    /// The agent ended its session. From the `SessionEnd` hook.
    SessionEnded { reason: String },
    /// The agent process exited. The core's PTY manager produces it.
    /// `code` is empty when a signal stopped the process.
    ProcessExited { code: Option<i32> },
}

/// Where a prompt came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputSource {
    /// Spoken by the owner and transcribed by Odyn.
    Voice,
    /// Typed into the pane.
    Keyboard,
    /// Sent with the `odyn` CLI.
    Cli,
}

/// Why a session needs the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttentionReason {
    /// The agent asks for permission to use a tool.
    Permission,
    /// The agent waits for input from the owner.
    Input,
    /// The agent finished the task.
    Finished,
    /// The agent stopped because of an error.
    Failed,
}

/// The state of a session at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    /// Started, with no work in progress.
    Idle,
    /// Busy with a prompt.
    Working,
    /// Blocked until the owner acts.
    Waiting,
    /// Hit an error.
    Error,
    /// Ended.
    Done,
}
