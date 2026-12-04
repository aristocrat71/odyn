mod common;

use std::collections::HashSet;
use std::mem::discriminant;

use odyn_core::{AttentionReason, Event, EventKind, InputSource, SessionStatus};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn round_trip<T: Serialize + DeserializeOwned>(value: &T) -> T {
    let json = serde_json::to_string(value).unwrap();
    serde_json::from_str(&json).unwrap()
}

#[test]
fn the_samples_cover_every_event_kind_once() {
    let kinds = common::kinds();
    let distinct: HashSet<_> = kinds.iter().map(|(_, kind)| discriminant(kind)).collect();
    assert_eq!(kinds.len(), 10);
    assert_eq!(distinct.len(), 10);
}

#[test]
fn every_event_kind_survives_a_round_trip() {
    for (name, kind) in common::kinds() {
        let event = common::event(kind);
        assert_eq!(round_trip(&event), event, "{name}");
    }
}

#[test]
fn empty_optional_fields_survive_a_round_trip() {
    let kinds = [
        EventKind::SessionStarted {
            project: "019ae8a4-3c00-7000-8000-000000000003".parse().unwrap(),
            cwd: "/tmp".into(),
            agent_kind: "codex".into(),
            agent_session_id: None,
        },
        EventKind::ProcessExited { code: None },
    ];
    for kind in kinds {
        let event: Event = common::event(kind);
        assert_eq!(round_trip(&event), event);
    }
}

#[test]
fn every_small_enum_value_survives_a_round_trip() {
    for source in [InputSource::Voice, InputSource::Keyboard, InputSource::Cli] {
        assert_eq!(round_trip(&source), source);
    }
    for reason in [
        AttentionReason::Permission,
        AttentionReason::Input,
        AttentionReason::Finished,
        AttentionReason::Failed,
    ] {
        assert_eq!(round_trip(&reason), reason);
    }
    for status in [
        SessionStatus::Idle,
        SessionStatus::Working,
        SessionStatus::Waiting,
        SessionStatus::Error,
        SessionStatus::Done,
    ] {
        assert_eq!(round_trip(&status), status);
    }
}
