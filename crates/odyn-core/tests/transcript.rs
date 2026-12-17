use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use odyn_core::SessionId;
use odyn_core::transcript::{Role, Transcripts, path_of};

/// A transcript as Claude Code writes it, with lines that are no messages.
const SAMPLE: &[&str] = &[
    r#"{"type":"mode","mode":"normal","sessionId":"c1"}"#,
    r#"{"type":"user","message":{"role":"user","content":"<command-name>/clear</command-name>"},"timestamp":"2026-12-17T09:00:00.000Z"}"#,
    r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"meta"}}"#,
    r#"{"type":"user","message":{"role":"user","content":"fix the resize bug"},"timestamp":"2026-12-17T09:00:01.500Z"}"#,
    r#"{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"thinking","thinking":""}]}}"#,
    r#"{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"text","text":"I read pty.rs."}]},"timestamp":"2026-12-17T09:00:02Z"}"#,
    r#"{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"tool_use","name":"Edit","input":{"file_path":"/w/pty.rs"}}]}}"#,
    r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"ok"}]}}"#,
    r#"{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"text","text":"It is fixed."}]}}"#,
    r#"{"type":"assistant","isSidechain":true,"message":{"id":"s1","role":"assistant","content":[{"type":"text","text":"subagent"}]}}"#,
    r#"{"type":"api-request-blob","message":{"role":"user","content":[{"type":"text","text":"not a message"}]}}"#,
    "not json",
];

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn folder() -> Folder {
    let folder = std::env::temp_dir().join(format!("odyn-transcript-{}", SessionId::generate()));
    fs::create_dir_all(&folder).unwrap();
    Folder(folder)
}

fn texts(transcripts: &Transcripts, path: &Path, count: usize) -> Vec<String> {
    let said = transcripts.last(path, count);
    said.into_iter().map(|said| said.text).collect()
}

#[test]
fn messages_are_prompts_and_answers_and_one_answer_joins_its_lines() {
    let folder = folder();
    let path = folder.0.join("c1.jsonl");
    fs::write(&path, SAMPLE.join("\n") + "\n").unwrap();
    let said = Transcripts::default().last(&path, 10);
    let roles: Vec<_> = said.iter().map(|said| said.role).collect();
    assert_eq!(roles, [Role::User, Role::Assistant]);
    assert_eq!(said[0].text, "fix the resize bug");
    assert_eq!(said[0].at, Some("2026-12-17T09:00:01.5Z".parse().unwrap()));
    assert_eq!(said[1].text, "I read pty.rs.\nIt is fixed.");
    assert_eq!(
        texts(&Transcripts::default(), &path, 1),
        ["I read pty.rs.\nIt is fixed."]
    );
}

#[test]
fn an_unchanged_file_is_not_read_again_and_a_longer_one_is_read_from_where_it_stopped() {
    let folder = folder();
    let path = folder.0.join("c1.jsonl");
    let prompt = |text: &str| format!(r#"{{"type":"user","message":{{"content":"{text}"}}}}"#);
    // The last line is still being written.
    let two = prompt("two");
    let (begun, rest) = two.split_at(two.len() - 4);
    fs::write(&path, prompt("one") + "\n" + begun).unwrap();
    let transcripts = Transcripts::default();
    assert_eq!(texts(&transcripts, &path, 5), ["one"]);

    // The same size with other bytes: only a new read would see "ONE".
    fs::write(&path, prompt("ONE") + "\n" + begun).unwrap();
    assert_eq!(texts(&transcripts, &path, 5), ["one"]);
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{rest}\n{}", prompt("three")).unwrap();
    assert_eq!(texts(&transcripts, &path, 5), ["one", "two", "three"]);
    assert_eq!(texts(&transcripts, &path, 2), ["two", "three"]);

    fs::write(&path, prompt("new") + "\n").unwrap();
    assert_eq!(texts(&transcripts, &path, 5), ["new"]);
    fs::remove_file(&path).unwrap();
    assert!(texts(&transcripts, &path, 5).is_empty());
}

#[test]
fn the_path_is_claude_codes_file_and_only_an_id_is_accepted() {
    let path = path_of(Path::new("/h/.claude"), Path::new("/w/app"), "5f1c-2e");
    assert_eq!(
        path,
        Some(PathBuf::from("/h/.claude/projects/-w-app/5f1c-2e.jsonl"))
    );
    assert_eq!(path_of(Path::new("/h"), Path::new("/w"), "../x"), None);
}

#[test]
fn the_edited_files_are_listed_once_the_last_edited_first_without_a_subagents() {
    let folder = folder();
    let path = folder.0.join("c1.jsonl");
    let tool = |name: &str, key: &str, file: &str, aside: bool| {
        let input =
            format!(r#"{{"type":"tool_use","name":"{name}","input":{{"{key}":"{file}"}}}}"#);
        let side = if aside { r#""isSidechain":true,"# } else { "" };
        format!(r#"{{"type":"assistant",{side}"message":{{"content":[{input}]}}}}"#)
    };
    let lines = [
        SAMPLE.join("\n"),
        tool("Write", "file_path", "/w/b.rs", false),
        tool("Read", "file_path", "/w/read.rs", false),
        tool("NotebookEdit", "notebook_path", "/w/n.ipynb", false),
        tool("Edit", "file_path", "/w/side.rs", true),
        tool("MultiEdit", "file_path", "/w/pty.rs", false),
    ];
    fs::write(&path, lines.join("\n") + "\n").unwrap();
    let files = Transcripts::default().files(&path);
    assert_eq!(files, ["/w/pty.rs", "/w/n.ipynb", "/w/b.rs"]);
}

#[test]
fn a_search_finds_messages_in_any_case_the_newest_first_cut_around_the_match() {
    let folder = folder();
    let path = folder.0.join("c1.jsonl");
    let long = format!("{} the Resize bug {}", "a".repeat(100), "b".repeat(100));
    let prompt = |text: &str| format!(r#"{{"type":"user","message":{{"content":"{text}"}}}}"#);
    fs::write(&path, [SAMPLE.join("\n"), prompt(&long)].join("\n") + "\n").unwrap();
    let found = Transcripts::default().search(&path, "RESIZE", 5);
    let texts: Vec<_> = found.iter().map(|said| said.text.as_str()).collect();
    let cut = format!("…{} the Resize bug {}…", "a".repeat(75), "b".repeat(75));
    assert_eq!(texts, [cut.as_str(), "fix the resize bug"]);
    assert_eq!(Transcripts::default().search(&path, "resize", 1).len(), 1);
    assert!(
        Transcripts::default()
            .search(&path, "nowhere", 5)
            .is_empty()
    );
}
