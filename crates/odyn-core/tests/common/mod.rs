use odyn_core::{AttentionReason, Event, EventKind, InputSource, SessionStatus};

/// One sample of each `EventKind` variant, named after its fixture file.
pub fn kinds() -> Vec<(&'static str, EventKind)> {
    vec![
        (
            "session_started",
            EventKind::SessionStarted {
                project: "019ae8a4-3c00-7000-8000-000000000003".parse().unwrap(),
                cwd: "/Users/owner/projects/odyn".into(),
                agent_kind: "claude".into(),
                agent_session_id: Some("5f1c2e0a-claude".into()),
            },
        ),
        (
            "prompt_submitted",
            EventKind::PromptSubmitted {
                source: InputSource::Keyboard,
            },
        ),
        (
            "tool_started",
            EventKind::ToolStarted {
                name: "Bash".into(),
            },
        ),
        (
            "tool_finished",
            EventKind::ToolFinished {
                name: "Bash".into(),
                ok: true,
            },
        ),
        (
            "needs_attention",
            EventKind::NeedsAttention {
                reason: AttentionReason::Permission,
            },
        ),
        ("attention_cleared", EventKind::AttentionCleared),
        ("turn_ended", EventKind::TurnEnded),
        (
            "status_changed",
            EventKind::StatusChanged {
                status: SessionStatus::Working,
            },
        ),
        (
            "session_ended",
            EventKind::SessionEnded {
                reason: "logout".into(),
            },
        ),
        ("process_exited", EventKind::ProcessExited { code: Some(0) }),
    ]
}

/// Wraps a kind in an event with fixed ids and a fixed time.
pub fn event(kind: EventKind) -> Event {
    Event {
        id: "019ae8a4-3c00-7000-8000-000000000001".parse().unwrap(),
        session: "019ae8a4-3c00-7000-8000-000000000002".parse().unwrap(),
        at: "2026-12-04T10:15:00Z".parse().unwrap(),
        kind,
    }
}
