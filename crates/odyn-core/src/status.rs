//! The status of a session, worked out from the events that its agent's hooks report.
//! The mapping is the one of section 5.2 of the requirements.

use serde::Serialize;

use crate::{AttentionReason, Event, EventKind, Timestamp};

/// What a session does now, as the left bar shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The agent runs and has no turn in progress: it started, or the owner interrupted it.
    Started,
    Working,
    /// Blocked until the owner acts.
    Waiting,
    /// The agent finished its turn.
    Done,
    Ended,
}

/// The status of one session, with the words for its one-line description.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub status: Status,
    /// The name of the tool that runs, or that needs a permission. Never its input.
    pub tool: Option<String>,
    /// Why the session waits. Empty in every other status.
    pub reason: Option<AttentionReason>,
    /// When the session got this status, in UTC.
    pub since: Timestamp,
}

/// The report of a session after `event`. `None` means that the event changes nothing.
pub fn after(now: Option<&Report>, event: &Event) -> Option<Report> {
    let status = now.map(|report| report.status);
    let tool = now.and_then(|report| report.tool.clone());
    let (status, tool, reason) = match &event.kind {
        // Claude Code also reports a start when it compacts in the middle of a turn.
        EventKind::SessionStarted { .. } if status == Some(Status::Working) => return None,
        EventKind::SessionStarted { .. } => (Status::Started, None, None),
        EventKind::PromptSubmitted { .. } => (Status::Working, None, None),
        EventKind::ToolStarted { name } => (Status::Working, Some(name.clone()), None),
        EventKind::ToolFinished { .. } | EventKind::AttentionCleared => {
            (Status::Working, None, None)
        }
        EventKind::NeedsAttention { reason } => match reason {
            AttentionReason::Permission => (Status::Waiting, tool, Some(*reason)),
            AttentionReason::Failed => (Status::Waiting, None, Some(*reason)),
            AttentionReason::Finished => (Status::Done, None, None),
            // "Idle" comes 60 seconds after the turn. It is news only if no end was reported.
            AttentionReason::Input if status == Some(Status::Working) => {
                (Status::Started, None, None)
            }
            AttentionReason::Input => return None,
        },
        EventKind::TurnEnded => (Status::Done, None, None),
        EventKind::SessionEnded { .. } | EventKind::ProcessExited { .. } => {
            (Status::Ended, None, None)
        }
        EventKind::StatusChanged { .. } => return None,
    };
    // A second report of the same status, such as the late `Notification`, keeps the time.
    let same = now.filter(|report| report.status == status && report.reason == reason);
    let since = same.map_or(event.at, |report| report.since);
    Some(Report {
        status,
        tool,
        reason,
        since,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EventId, InputSource, SessionId, SessionStatus};

    const EARLY: &str = "2026-12-04T10:15:00Z";
    const LATE: &str = "2026-12-04T10:16:00Z";

    fn event(kind: EventKind) -> Event {
        Event {
            id: EventId::generate(),
            session: SessionId::generate(),
            at: LATE.parse().unwrap(),
            kind,
        }
    }

    fn report(status: Status, tool: Option<&str>, reason: Option<AttentionReason>) -> Report {
        Report {
            status,
            tool: tool.map(String::from),
            reason,
            since: EARLY.parse().unwrap(),
        }
    }

    /// The status, the tool and the reason after `kind`, from the report `now`.
    fn next(now: Option<&Report>, kind: EventKind) -> Option<(Status, Option<String>, bool)> {
        let report = after(now, &event(kind))?;
        Some((report.status, report.tool, report.reason.is_some()))
    }

    fn attention(reason: AttentionReason) -> EventKind {
        EventKind::NeedsAttention { reason }
    }

    fn tool_started() -> EventKind {
        EventKind::ToolStarted {
            name: "Bash".into(),
        }
    }

    #[test]
    fn session_start_gives_started() {
        let start = || EventKind::SessionStarted {
            project: crate::ProjectId::generate(),
            cwd: "/code/odyn".into(),
            agent_kind: "claude".into(),
            agent_session_id: None,
        };
        assert_eq!(next(None, start()), Some((Status::Started, None, false)));
        let done = report(Status::Done, None, None);
        assert_eq!(next(Some(&done), start()).unwrap().0, Status::Started);
        let working = report(Status::Working, Some("Bash"), None);
        assert_eq!(next(Some(&working), start()), None);
    }

    #[test]
    fn user_prompt_submit_gives_working() {
        let source = InputSource::Keyboard;
        let prompt = || EventKind::PromptSubmitted { source };
        assert_eq!(next(None, prompt()), Some((Status::Working, None, false)));
        let waiting = report(
            Status::Waiting,
            Some("Bash"),
            Some(AttentionReason::Permission),
        );
        let cleared = (Status::Working, None, false);
        assert_eq!(next(Some(&waiting), prompt()), Some(cleared));
    }

    #[test]
    fn pre_tool_use_gives_working_with_the_tool() {
        let bash = Some("Bash".to_string());
        assert_eq!(
            next(None, tool_started()),
            Some((Status::Working, bash, false))
        );
    }

    #[test]
    fn post_tool_use_gives_working_and_clears_waiting() {
        let waiting = report(
            Status::Waiting,
            Some("Bash"),
            Some(AttentionReason::Permission),
        );
        for ok in [true, false] {
            let name = "Bash".into();
            let finished = EventKind::ToolFinished { name, ok };
            let want = Some((Status::Working, None, false));
            assert_eq!(next(Some(&waiting), finished), want);
        }
    }

    #[test]
    fn a_permission_request_gives_waiting_and_keeps_the_tool() {
        let working = after(None, &event(tool_started())).unwrap();
        let asked = after(
            Some(&working),
            &event(attention(AttentionReason::Permission)),
        );
        let asked = asked.unwrap();
        assert_eq!(asked.status, Status::Waiting);
        assert_eq!(asked.tool.as_deref(), Some("Bash"));
        assert_eq!(asked.reason, Some(AttentionReason::Permission));
    }

    #[test]
    fn the_late_notification_of_a_permission_keeps_the_time() {
        let waiting = report(
            Status::Waiting,
            Some("Bash"),
            Some(AttentionReason::Permission),
        );
        let again = after(
            Some(&waiting),
            &event(attention(AttentionReason::Permission)),
        );
        assert_eq!(again, Some(waiting));
        let fresh = after(None, &event(EventKind::TurnEnded)).unwrap();
        assert_eq!(fresh.since, LATE.parse().unwrap());
    }

    #[test]
    fn the_idle_notification_changes_nothing_after_a_reported_end() {
        let idle = || attention(AttentionReason::Input);
        let done = report(Status::Done, None, None);
        assert_eq!(next(Some(&done), idle()), None);
        assert_eq!(next(None, idle()), None);
        let waiting = report(Status::Waiting, None, Some(AttentionReason::Permission));
        assert_eq!(next(Some(&waiting), idle()), None);
        // A turn that the owner interrupted reports no end. The agent is ready again.
        let working = report(Status::Working, Some("Bash"), None);
        assert_eq!(
            next(Some(&working), idle()),
            Some((Status::Started, None, false))
        );
    }

    #[test]
    fn a_denied_permission_gives_working() {
        let waiting = report(
            Status::Waiting,
            Some("Bash"),
            Some(AttentionReason::Permission),
        );
        let denied = next(Some(&waiting), EventKind::AttentionCleared);
        assert_eq!(denied, Some((Status::Working, None, false)));
    }

    #[test]
    fn stop_gives_done() {
        let working = report(Status::Working, Some("Bash"), None);
        let done = (Status::Done, None, false);
        assert_eq!(
            next(Some(&working), EventKind::TurnEnded),
            Some(done.clone())
        );
        let finished = attention(AttentionReason::Finished);
        assert_eq!(next(Some(&working), finished), Some(done));
    }

    #[test]
    fn a_failed_stop_gives_waiting_with_its_reason() {
        let working = report(Status::Working, Some("Bash"), None);
        let failed = after(Some(&working), &event(attention(AttentionReason::Failed))).unwrap();
        assert_eq!((failed.status, failed.tool), (Status::Waiting, None));
        assert_eq!(failed.reason, Some(AttentionReason::Failed));
    }

    #[test]
    fn session_end_and_the_exit_of_the_program_give_ended() {
        let working = report(Status::Working, Some("Bash"), None);
        let reason = "prompt_input_exit".into();
        let ended = Some((Status::Ended, None, false));
        assert_eq!(
            next(Some(&working), EventKind::SessionEnded { reason }),
            ended
        );
        let exited = EventKind::ProcessExited { code: None };
        assert_eq!(next(Some(&working), exited.clone()), ended);
        assert_eq!(next(None, exited), ended);
    }

    #[test]
    fn a_status_event_of_the_core_changes_nothing() {
        let status = SessionStatus::Working;
        assert_eq!(next(None, EventKind::StatusChanged { status }), None);
    }

    #[test]
    fn a_report_travels_as_snake_case_json_with_a_utc_time() {
        let waiting = report(
            Status::Waiting,
            Some("Bash"),
            Some(AttentionReason::Permission),
        );
        let want = serde_json::json!({
            "status": "waiting", "tool": "Bash", "reason": "permission", "since": EARLY,
        });
        assert_eq!(serde_json::to_value(&waiting).unwrap(), want);
    }
}
