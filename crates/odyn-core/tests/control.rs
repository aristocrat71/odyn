#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use odyn_core::SessionId;
use odyn_core::control::{self, Answer, Ask, Request};
use odyn_core::socket::{Listener, MAX_ANSWER, ask, control_address, send};
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(5);
const SLOW: Duration = Duration::from_millis(1500);

/// A folder of its own for one test, with a short name: a socket path is at most 104 bytes.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let id = SessionId::generate().to_string();
        Self(std::env::temp_dir().join(format!("odyn-{}", &id[24..])))
    }

    fn status(&self) -> PathBuf {
        self.0.join("run/odyn.sock")
    }

    fn control(&self) -> PathBuf {
        control_address(&self.status())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Answers a ping with the caller, takes long for a caller, and gives too much for none.
fn controller(folder: &Folder) -> Listener {
    let slow = folder.0.join("slow");
    Listener::bind_control(&folder.control(), move |line| {
        control::serve(line, |request| match request.caller {
            Some(caller) if slow.exists() => {
                thread::sleep(SLOW);
                Answer::Data(json!(caller))
            }
            Some(caller) => Answer::Data(json!(caller)),
            None => Answer::Data(json!("x".repeat(MAX_ANSWER))),
        })
    })
    .unwrap()
}

fn ping(address: &Path, caller: Option<SessionId>) -> Answer {
    let request = Request {
        caller,
        ask: Ask::Ping,
    };
    let line = ask(address, &request.to_line(), TIMEOUT).unwrap();
    serde_json::from_slice(&line).unwrap()
}

#[test]
fn the_control_socket_sits_beside_the_status_socket() {
    let status = PathBuf::from("/run/odyn/odyn.sock");
    assert_eq!(
        control_address(&status),
        PathBuf::from("/run/odyn/odyn-control.sock")
    );
}

#[test]
fn an_answer_carries_data_and_a_bad_request_gets_an_error() {
    let folder = Folder::new();
    let _listener = controller(&folder);
    let caller = SessionId::generate();
    assert_eq!(
        ping(&folder.control(), Some(caller)),
        Answer::Data(json!(caller))
    );

    let line = ask(
        &folder.control(),
        br#"{"caller":null,"ask":{"kind":"fly"}}"#,
        TIMEOUT,
    )
    .unwrap();
    let answer: Answer = serde_json::from_slice(&line).unwrap();
    assert!(matches!(answer, Answer::Error(reason) if reason.contains("not understood")));
}

#[test]
fn an_answer_that_is_too_large_becomes_an_error() {
    let folder = Folder::new();
    let _listener = controller(&folder);
    let answer = ping(&folder.control(), None);
    assert!(matches!(answer, Answer::Error(reason) if reason.contains("larger than")));
}

#[test]
fn a_slow_request_holds_up_no_status_event_and_no_other_request() {
    let folder = Folder::new();
    let _controller = controller(&folder);
    let _status = Listener::bind(&folder.status(), |_| Ok(())).unwrap();
    std::fs::write(folder.0.join("slow"), "").unwrap();

    let (done, waited) = mpsc::channel();
    let address = folder.control();
    thread::spawn(move || done.send(ping(&address, Some(SessionId::generate()))));
    thread::sleep(Duration::from_millis(100));

    let start = Instant::now();
    send(&folder.status(), b"event", TIMEOUT).unwrap();
    assert!(start.elapsed() < SLOW / 3, "{:?}", start.elapsed());
    std::fs::remove_file(folder.0.join("slow")).unwrap();
    let caller = SessionId::generate();
    assert_eq!(
        ping(&folder.control(), Some(caller)),
        Answer::Data(json!(caller))
    );
    assert!(start.elapsed() < SLOW / 3, "{:?}", start.elapsed());
    assert!(waited.recv_timeout(TIMEOUT).is_ok());
}
