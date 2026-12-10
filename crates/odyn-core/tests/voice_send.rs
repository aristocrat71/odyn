#![cfg(unix)]
//! A transcript goes to a session only when the owner confirms it, and then to that one
//! session. Real PTYs, a stand-in model, and the calls that the app makes.

use odyn_core::speech::voice::Voice;
use odyn_core::speech::{SpeechEngine, SpeechError};
use odyn_core::{CommandBuilder, Registry, SessionId, Size};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const SIZE: Size = Size { rows: 24, cols: 80 };
const HEARD: &str = "run the tests";
/// `HEARD` as the talk bar sends it: one bracketed paste, then Enter.
const SENT: &str = "1b 5b 32 30 30 7e 72 75 6e 20 74 68 65 20 74 65 73 74 73 1b 5b 32 30 31 7e 0d";
const MARK: &str = "6d 61 72 6b";

/// An engine that hears the same words in every sound.
struct Fake(bool);

impl SpeechEngine for Fake {
    fn load(&mut self) -> Result<(), SpeechError> {
        self.0 = true;
        Ok(())
    }
    fn is_loaded(&self) -> bool {
        self.0
    }
    fn transcribe(&mut self, _: &[f32]) -> Result<String, SpeechError> {
        Ok(HEARD.into())
    }
    fn unload(&mut self) {
        self.0 = false;
    }
}

/// What the app does at the release of the talk key: the recording becomes text.
fn hear() -> String {
    let voice = Voice::new(|_| Box::new(Fake(false)));
    voice
        .hear(Path::new("model.gguf"), &[0.25; 16_000])
        .unwrap()
}

/// A session that prints, as hex, the first `count` bytes it gets, and then "end".
fn session(registry: &Registry, count: usize) -> (SessionId, Receiver<Vec<u8>>) {
    let script = format!("stty raw -echo; echo ready; head -c {count} | od -An -v -tx1; echo end");
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", &script]);
    let project = registry.add_project(Path::new("/tmp")).id;
    let (tx, output) = mpsc::channel();
    let on_output = move |bytes| {
        let _ = tx.send(bytes);
    };
    let info = registry.create(project, command, SIZE, on_output, |_| {});
    let id = info.unwrap().id;
    read_to(&output, "ready");
    (id, output)
}

/// The output up to `text`, with every run of white space as one space.
fn read_to(output: &Receiver<Vec<u8>>, text: &str) -> String {
    let mut seen = String::new();
    while !seen.contains(text) {
        let bytes = output.recv_timeout(Duration::from_secs(10));
        seen.push_str(&String::from_utf8_lossy(&bytes.expect(text)));
    }
    seen.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first bytes that the session got, as hex. "mark" is typed to fill what is still open.
fn got(registry: &Registry, id: SessionId, output: &Receiver<Vec<u8>>) -> String {
    registry.get(id).unwrap().write(b"mark").unwrap();
    let seen = read_to(output, "end");
    seen.trim_end_matches("end").trim().to_string()
}

#[test]
fn a_confirmed_transcript_is_written_to_the_open_session_only() {
    let registry = Registry::default();
    let (open, open_output) = session(&registry, 26);
    let (other, other_output) = session(&registry, 4);

    let transcript = hear();
    // Enter in the talk bar: the app's `pty_send` makes this call for the open session.
    registry
        .get(open)
        .unwrap()
        .send_command(&transcript)
        .unwrap();

    assert_eq!(read_to(&open_output, "end"), format!("{SENT} end"));
    assert_eq!(got(&registry, other, &other_output), MARK);
}

#[test]
fn a_cancelled_transcript_is_written_to_no_session() {
    let registry = Registry::default();
    let (open, open_output) = session(&registry, 4);
    let (other, other_output) = session(&registry, 4);

    // Esc in the talk bar: the text is dropped, and the app is asked for nothing.
    let transcript = hear();
    assert_eq!(transcript, HEARD);
    drop(transcript);

    assert_eq!(got(&registry, open, &open_output), MARK);
    assert_eq!(got(&registry, other, &other_output), MARK);
}
