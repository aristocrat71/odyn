use odyn_core::Event;
use serde_json::{Value, json};

fn valid() -> Value {
    json!({
        "id": "019ae8a4-3c00-7000-8000-000000000001",
        "session": "019ae8a4-3c00-7000-8000-000000000002",
        "at": "2026-12-04T10:15:00Z",
        "kind": { "type": "tool_finished", "name": "Bash", "ok": true }
    })
}

fn assert_rejected(json: &str) {
    let result = serde_json::from_str::<Event>(json);
    assert!(result.is_err(), "accepted: {json}");
}

fn assert_rejected_after(change: impl FnOnce(&mut Value)) {
    let mut event = valid();
    change(&mut event);
    assert_rejected(&event.to_string());
}

#[test]
fn the_valid_base_event_parses() {
    serde_json::from_str::<Event>(&valid().to_string()).unwrap();
}

#[test]
fn rejects_an_unknown_type() {
    assert_rejected_after(|e| e["kind"]["type"] = json!("tool_exploded"));
}

#[test]
fn rejects_a_kind_without_a_type() {
    assert_rejected_after(|e| {
        e["kind"].as_object_mut().unwrap().remove("type");
    });
}

#[test]
fn rejects_a_missing_field() {
    assert_rejected_after(|e| {
        e["kind"].as_object_mut().unwrap().remove("ok");
    });
    assert_rejected_after(|e| {
        e.as_object_mut().unwrap().remove("at");
    });
}

#[test]
fn rejects_a_wrong_field_type() {
    assert_rejected_after(|e| e["kind"]["ok"] = json!("yes"));
    assert_rejected_after(|e| e["kind"]["name"] = json!(7));
}

#[test]
fn rejects_an_unknown_enum_value() {
    assert_rejected_after(|e| {
        e["kind"] = json!({ "type": "prompt_submitted", "source": "telepathy" })
    });
}

#[test]
fn rejects_a_bad_id_or_time() {
    assert_rejected_after(|e| e["id"] = json!("not-a-uuid"));
    assert_rejected_after(|e| e["at"] = json!("yesterday"));
}

#[test]
fn rejects_broken_json() {
    assert_rejected("");
    assert_rejected("{");
    assert_rejected("[]");
}
