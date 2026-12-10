#![cfg(unix)]

use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use odyn_core::{CommandBuilder, Exit, Session, Size};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(10);

/// A session that runs a shell script, with its output and its exit on channels.
struct Running {
    session: Session,
    output: Receiver<Vec<u8>>,
    exit: Receiver<Exit>,
    seen: Vec<u8>,
}

fn run(script: &str) -> Running {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", script]);
    let (out_tx, output) = mpsc::channel();
    let (exit_tx, exit) = mpsc::channel();
    let on_output = move |bytes| {
        let _ = out_tx.send(bytes);
    };
    let on_exit = move |exit| {
        let _ = exit_tx.send(exit);
    };
    let session = Session::start(command, SIZE, on_output, on_exit).unwrap();
    Running {
        session,
        output,
        exit,
        seen: Vec::new(),
    }
}

impl Running {
    /// Waits until the output so far contains `text`, and returns what follows it.
    fn after(&mut self, text: &str) -> String {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let seen = String::from_utf8_lossy(&self.seen).into_owned();
            if let Some(at) = seen.find(text) {
                return seen[at + text.len()..].to_string();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            match self.output.recv_timeout(left) {
                Ok(bytes) => self.seen.extend(bytes),
                Err(_) => panic!("{text:?} is not in the output:\n{seen}"),
            }
        }
    }
}

/// Starts a program that prints, as hex, the first `count` bytes it gets.
/// Raw mode stops the terminal from changing or echoing them.
fn hex_echo(count: usize) -> Running {
    let mut running = run(&format!(
        "stty raw -echo; echo ready; head -c {count} | od -An -v -tx1; echo end"
    ));
    running.after("ready");
    running
}

impl Running {
    fn echoed_hex(&mut self) -> String {
        self.after("end");
        let dump = self.after("ready");
        dump.split("end")
            .next()
            .unwrap()
            .split_whitespace()
            .collect()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn a_talk_bar_command_arrives_as_one_bracketed_paste_then_enter() {
    let command = "echo one\necho 'two' ✓";
    let want = "\x1b[200~echo one\recho 'two' ✓\x1b[201~\r";
    let mut running = hex_echo(want.len());
    running.session.send_command(command).unwrap();
    assert_eq!(running.echoed_hex(), hex(want.as_bytes()));
}

#[test]
fn passed_keys_reach_the_program_unchanged() {
    let keys = b"\x1b[A\x1b[Z\t\x1b\x16\r";
    let mut running = hex_echo(keys.len());
    running.session.write(keys).unwrap();
    assert_eq!(running.echoed_hex(), hex(keys));
}

#[test]
fn fast_output_arrives_whole_and_in_order() {
    let mut running = run("seq 1 20000; echo end");
    running.after("end");
    let text = String::from_utf8_lossy(&running.seen).replace('\r', "");
    let want: String = (1..=20000).map(|n| format!("{n}\n")).collect();
    assert_eq!(text, format!("{want}end\n"));
}

#[test]
fn ctrl_c_stops_a_running_program() {
    let mut running = run("echo ready; sleep 100");
    running.after("ready");
    running.session.write(b"\x03").unwrap();
    let exit = running.exit.recv_timeout(TIMEOUT).unwrap();
    assert_ne!(exit, Exit { code: Some(0) });
}

#[test]
fn reports_the_exit_code_after_the_last_output() {
    let running = run("echo bye; exit 3");
    assert_eq!(
        running.exit.recv_timeout(TIMEOUT).unwrap(),
        Exit { code: Some(3) }
    );
    assert!(
        running
            .output
            .try_iter()
            .flatten()
            .eq(b"bye\r\n".iter().copied())
    );
}

#[test]
fn dropping_the_session_stops_the_program() {
    let mut running = run("echo ready; sleep 300");
    running.after("ready");
    let pid = running.session.pid().unwrap().to_string();
    let exit = running.exit;
    drop(running.session);
    assert_eq!(exit.recv_timeout(TIMEOUT).unwrap(), Exit { code: None });

    let alive = || {
        let mut probe = std::process::Command::new("kill");
        probe.args(["-0", &pid]).stderr(std::process::Stdio::null());
        probe.status().unwrap().success()
    };
    let deadline = Instant::now() + TIMEOUT;
    while alive() {
        assert!(Instant::now() < deadline, "process {pid} is still running");
        thread::sleep(Duration::from_millis(50));
    }
}
