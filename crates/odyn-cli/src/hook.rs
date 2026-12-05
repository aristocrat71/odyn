//! The data that Claude Code gives a hook on standard input, and the status event it
//! becomes. Prompts, tool input, tool output and answers are never read.

use std::path::PathBuf;

use odyn_core::{AttentionReason, Event, EventId, EventKind, InputSource, Notice};
use odyn_core::{ProjectId, SessionId, Timestamp};
use serde::Deserialize;

/// The fields of the hook data that Odyn uses. All other fields are skipped.
#[derive(Debug, Deserialize)]
pub struct Hook {
    hook_event_name: String,
    /// Claude Code's own id of the conversation.
    session_id: Option<String>,
    cwd: Option<PathBuf>,
    tool_name: Option<String>,
    notification_type: Option<String>,
    reason: Option<String>,
}

impl Hook {
    /// The event of this hook, for the pane `session`. `None` for a hook that says
    /// nothing about the status, and for one that lacks a field of its event.
    pub fn notice(self, session: SessionId, project: Option<ProjectId>) -> Option<Notice> {
        let attention = |reason| EventKind::NeedsAttention { reason };
        let kind = match self.hook_event_name.as_str() {
            "SessionStart" => EventKind::SessionStarted {
                project: project?,
                cwd: self.cwd?,
                agent_kind: "claude".into(),
                agent_session_id: self.session_id.clone(),
            },
            // The hook does not know if the owner spoke or typed. The app does.
            "UserPromptSubmit" => EventKind::PromptSubmitted {
                source: InputSource::Keyboard,
            },
            "PreToolUse" => EventKind::ToolStarted {
                name: self.tool_name?,
            },
            "PostToolUse" | "PostToolUseFailure" => EventKind::ToolFinished {
                name: self.tool_name?,
                ok: self.hook_event_name == "PostToolUse",
            },
            "PermissionRequest" => attention(AttentionReason::Permission),
            "PermissionDenied" => EventKind::AttentionCleared,
            "Notification" => match self.notification_type?.as_str() {
                "permission_prompt" => attention(AttentionReason::Permission),
                "idle_prompt" => attention(AttentionReason::Input),
                _ => return None,
            },
            "Stop" => EventKind::TurnEnded,
            "StopFailure" => attention(AttentionReason::Failed),
            "SessionEnd" => EventKind::SessionEnded {
                reason: self.reason.unwrap_or_default(),
            },
            _ => return None,
        };
        let event = Event {
            id: EventId::generate(),
            session,
            at: Timestamp::now(),
            kind,
        };
        Some(Notice {
            event,
            agent_session_id: self.session_id,
        })
    }
}
