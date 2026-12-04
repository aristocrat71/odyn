mod common;

use std::fs;
use std::path::Path;

use odyn_core::Event;
use serde_json::Value;

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.json"));
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_event_kind_writes_its_fixture_json() {
    for (name, kind) in common::kinds() {
        let expected: Value = serde_json::from_str(&fixture(name)).unwrap();
        let written = serde_json::to_value(common::event(kind)).unwrap();
        assert_eq!(written, expected, "{name}");
    }
}

#[test]
fn every_fixture_reads_back_as_its_event() {
    for (name, kind) in common::kinds() {
        let read: Event = serde_json::from_str(&fixture(name)).unwrap();
        assert_eq!(read, common::event(kind), "{name}");
    }
}
