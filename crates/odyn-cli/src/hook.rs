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

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str =
        r#""session_id":"5f1c2e0a","transcript_path":"/t.jsonl","cwd":"/code/odyn""#;

    fn notice(rest: &str) -> Option<Notice> {
        let hook: Hook = serde_json::from_str(&format!("{{{COMMON},{rest}}}")).unwrap();
        let session = "019ae8a4-3c00-7000-8000-000000000002".parse().unwrap();
        let project = "019ae8a4-3c00-7000-8000-000000000003".parse().ok();
        hook.notice(session, project)
    }

    fn kind(rest: &str) -> EventKind {
        notice(rest).unwrap().event.kind
    }

    #[test]
    fn each_hook_of_the_settings_file_gives_its_event() {
        let attention = |reason| EventKind::NeedsAttention { reason };
        let tool = |ok| EventKind::ToolFinished {
            name: "Bash".into(),
            ok,
        };
        let cases = [
            (
                r#""hook_event_name":"UserPromptSubmit","prompt":"a secret""#,
                EventKind::PromptSubmitted {
                    source: InputSource::Keyboard,
                },
            ),
            (
                r#""hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"x"}"#,
                EventKind::ToolStarted {
                    name: "Bash".into(),
                },
            ),
            (
                r#""hook_event_name":"PostToolUse","tool_name":"Bash","tool_response":{}"#,
                tool(true),
            ),
            (
                r#""hook_event_name":"PostToolUseFailure","tool_name":"Bash""#,
                tool(false),
            ),
            (
                r#""hook_event_name":"PermissionRequest","tool_name":"Bash""#,
                attention(AttentionReason::Permission),
            ),
            (
                r#""hook_event_name":"PermissionDenied""#,
                EventKind::AttentionCleared,
            ),
            (
                r#""hook_event_name":"Notification","notification_type":"permission_prompt""#,
                attention(AttentionReason::Permission),
            ),
            (
                r#""hook_event_name":"Notification","notification_type":"idle_prompt""#,
                attention(AttentionReason::Input),
            ),
            (
                r#""hook_event_name":"Stop","last_assistant_message":"ok""#,
                EventKind::TurnEnded,
            ),
            (
                r#""hook_event_name":"StopFailure""#,
                attention(AttentionReason::Failed),
            ),
            (
                r#""hook_event_name":"SessionEnd","reason":"prompt_input_exit""#,
                EventKind::SessionEnded {
                    reason: "prompt_input_exit".into(),
                },
            ),
        ];
        for (rest, want) in cases {
            assert_eq!(kind(rest), want, "{rest}");
        }
    }

    #[test]
    fn the_start_names_the_project_the_folder_and_the_conversation() {
        let start = r#""hook_event_name":"SessionStart","source":"startup""#;
        let EventKind::SessionStarted {
            project,
            cwd,
            agent_kind,
            agent_session_id,
        } = kind(start)
        else {
            panic!("not a start");
        };
        assert_eq!(project.to_string(), "019ae8a4-3c00-7000-8000-000000000003");
        assert_eq!(cwd, PathBuf::from("/code/odyn"));
        assert_eq!(agent_kind, "claude");
        assert_eq!(agent_session_id.as_deref(), Some("5f1c2e0a"));

        let hook: Hook = serde_json::from_str(&format!("{{{COMMON},{start}}}")).unwrap();
        assert_eq!(hook.notice(SessionId::generate(), None), None);
    }

    #[test]
    fn every_event_has_the_conversation_id_and_no_content() {
        let stop = notice(r#""hook_event_name":"Stop","last_assistant_message":"a secret""#);
        let stop = stop.unwrap();
        assert_eq!(stop.agent_session_id.as_deref(), Some("5f1c2e0a"));
        let prompt = notice(r#""hook_event_name":"UserPromptSubmit","prompt":"a secret""#);
        for sent in [stop, prompt.unwrap()] {
            let line = String::from_utf8(sent.to_line()).unwrap();
            assert!(
                !line.contains("secret") && !line.contains("/t.jsonl"),
                "{line}"
            );
        }
    }

    /// The hooks of one session in order, with the status that the app shows after each.
    #[test]
    fn each_hook_gives_the_status_of_the_mapping() {
        use odyn_core::status::{self, Status};
        let story = [
            (
                r#""hook_event_name":"SessionStart","source":"startup""#,
                Status::Started,
            ),
            (r#""hook_event_name":"UserPromptSubmit""#, Status::Working),
            (
                r#""hook_event_name":"PreToolUse","tool_name":"Bash""#,
                Status::Working,
            ),
            (
                r#""hook_event_name":"PermissionRequest","tool_name":"Bash""#,
                Status::Waiting,
            ),
            (
                r#""hook_event_name":"Notification","notification_type":"permission_prompt""#,
                Status::Waiting,
            ),
            (
                r#""hook_event_name":"PostToolUse","tool_name":"Bash""#,
                Status::Working,
            ),
            (r#""hook_event_name":"PermissionRequest""#, Status::Waiting),
            (r#""hook_event_name":"PermissionDenied""#, Status::Working),
            (
                r#""hook_event_name":"PostToolUseFailure","tool_name":"Bash""#,
                Status::Working,
            ),
            (r#""hook_event_name":"Stop""#, Status::Done),
            // Hooks that say nothing new keep the status: the late idle text, and others.
            (r#""hook_event_name":"SubagentStop""#, Status::Done),
            (
                r#""hook_event_name":"Notification","notification_type":"idle_prompt""#,
                Status::Done,
            ),
            (r#""hook_event_name":"StopFailure""#, Status::Waiting),
            (
                r#""hook_event_name":"SessionEnd","reason":"other""#,
                Status::Ended,
            ),
        ];
        let mut report = None;
        for (rest, want) in story {
            let event = notice(rest).map(|notice| notice.event);
            let next = event.and_then(|event| status::after(report.as_ref(), &event));
            report = next.or(report);
            assert_eq!(
                report.as_ref().map(|report| report.status),
                Some(want),
                "{rest}"
            );
        }
    }

    #[test]
    fn a_hook_with_no_status_gives_nothing() {
        assert_eq!(notice(r#""hook_event_name":"SubagentStop""#), None);
        assert_eq!(notice(r#""hook_event_name":"FromTheFuture""#), None);
        assert_eq!(notice(r#""hook_event_name":"Notification""#), None);
        let other = r#""hook_event_name":"Notification","notification_type":"auth_success""#;
        assert_eq!(notice(other), None);
        assert_eq!(notice(r#""hook_event_name":"PreToolUse""#), None);
    }
}
