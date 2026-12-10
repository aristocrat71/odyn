use std::io::Read;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use odyn_core::{CommandBuilder, Exit, Pty, Size};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(10);

/// Reads the program's output on a thread, so a test can wait for a line with a time limit.
struct Output {
    chunks: Receiver<Vec<u8>>,
    text: String,
}

impl Output {
    fn of(pty: &Pty) -> Self {
        let mut reader = pty.reader().unwrap();
        let (tx, chunks) = mpsc::channel();
        thread::spawn(move || {
            let mut buf = [0; 4096];
            // Keep reading when nobody listens: closing a Windows PTY can wait for its output.
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                let _ = tx.send(buf[..n].to_vec());
            }
        });
        Self {
            chunks,
            text: String::new(),
        }
    }

    /// Waits for a whole line that matches, ignoring terminal escape codes.
    fn line(&mut self, matches: impl Fn(&str) -> bool) -> String {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let plain = strip_escapes(&self.text);
            if let Some(line) = plain.lines().map(str::trim).find(|l| matches(l)) {
                return line.to_string();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            match self.chunks.recv_timeout(left) {
                Ok(chunk) => self.text.push_str(&String::from_utf8_lossy(&chunk)),
                Err(_) => panic!("no matching line in output:\n{plain}"),
            }
        }
    }
}

fn strip_escapes(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => while !matches!(chars.next(), Some('@'..='~') | None) {},
                Some(']') => skip_title(&mut chars),
                _ => {}
            },
            _ => out.push(c),
        }
    }
    out
}

/// Skips a window title. It ends with BEL or ESC \, and on Windows it holds a path.
fn skip_title(chars: &mut std::str::Chars) {
    loop {
        match chars.next() {
            Some('\u{7}') | None => return,
            Some('\u{1b}') => {
                chars.next();
                return;
            }
            _ => {}
        }
    }
}

fn command(program: &str, args: &[&str]) -> CommandBuilder {
    let mut command = CommandBuilder::new(program);
    command.args(args);
    command
}

fn shell() -> CommandBuilder {
    command(if cfg!(windows) { "cmd.exe" } else { "/bin/sh" }, &[])
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    let mut probe = std::process::Command::new("kill");
    probe
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null());
    probe.status().unwrap().success()
}

#[cfg(windows)]
fn alive(pid: u32) -> bool {
    let filter = format!("PID eq {pid}");
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &filter, "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&pid.to_string())
}

fn assert_gone(pid: u32) {
    let deadline = Instant::now() + TIMEOUT;
    while alive(pid) {
        assert!(Instant::now() < deadline, "process {pid} is still running");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_shell_echoes_back() {
    let mut pty = Pty::spawn(shell(), SIZE).unwrap();
    let mut output = Output::of(&pty);
    pty.write(b"echo odyn-ok\r").unwrap();
    // A shell that was not ready yet prints its prompt in front of the answer.
    output.line(|l| l.ends_with("odyn-ok") && !l.contains("echo"));
}

#[cfg(unix)]
#[test]
fn a_running_program_sees_the_new_size() {
    let script = "trap 'stty size' WINCH; echo ready; while :; do sleep 0.1; done";
    let pty = Pty::spawn(command("/bin/sh", &["-c", script]), SIZE).unwrap();
    let mut output = Output::of(&pty);
    output.line(|l| l == "ready");
    pty.resize(Size {
        rows: 40,
        cols: 120,
    })
    .unwrap();
    output.line(|l| l == "40 120");
}

#[cfg(windows)]
#[test]
fn a_running_program_sees_the_new_size() {
    let mut pty = Pty::spawn(shell(), SIZE).unwrap();
    let mut output = Output::of(&pty);
    pty.resize(Size {
        rows: 40,
        cols: 120,
    })
    .unwrap();
    let query = "[Console]::WindowHeight,[Console]::WindowWidth -join ' '";
    pty.write(format!("powershell -NoProfile -Command \"{query}\"\r").as_bytes())
        .unwrap();
    output.line(|l| l == "40 120");
}

#[cfg(unix)]
#[test]
fn stop_leaves_no_process_behind() {
    let script = "sleep 300 & echo \"pid=$!\"; wait";
    let mut pty = Pty::spawn(command("/bin/sh", &["-c", script]), SIZE).unwrap();
    let mut output = Output::of(&pty);
    let line = output.line(|l| l.starts_with("pid="));
    let grandchild: u32 = line["pid=".len()..].parse().unwrap();
    let child = pty.pid().unwrap();

    assert_eq!(pty.stop().unwrap(), Exit { code: None });
    assert_gone(child);
    assert_gone(grandchild);
}

#[cfg(windows)]
#[test]
fn stop_leaves_no_process_behind() {
    let mut pty = Pty::spawn(shell(), SIZE).unwrap();
    let _output = Output::of(&pty);
    let child = pty.pid().unwrap();
    pty.stop().unwrap();
    assert_gone(child);
}

#[test]
fn dropping_the_pty_stops_the_program() {
    let pty = Pty::spawn(shell(), SIZE).unwrap();
    let _output = Output::of(&pty);
    let child = pty.pid().unwrap();
    drop(pty);
    assert_gone(child);
}

#[test]
fn reports_exit_code_3() {
    let exit_3 = if cfg!(windows) {
        command("cmd.exe", &["/C", "exit 3"])
    } else {
        command("/bin/sh", &["-c", "exit 3"])
    };
    let mut pty = Pty::spawn(exit_3, SIZE).unwrap();
    let _output = Output::of(&pty);
    assert_eq!(pty.wait().unwrap(), Exit { code: Some(3) });
}
