//! `odyn statusline`: Claude Code runs it as its status line command. It sends the folder,
//! the model and the context use to the app, and shows the owner's own status line unchanged.
//! It prints nothing itself and always exits with 0, also when the app does not run.

use std::env;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use odyn_core::details::{Details, Update};
use odyn_core::notice::SESSION_ENV;
use odyn_core::{socket, statusline};
use serde_json::Value;

/// All the time that the app gets to take the details.
const DEADLINE: Duration = Duration::from_millis(300);
/// Claude Code writes the data at once. Input that does not end shows nothing.
const INPUT: Duration = Duration::from_secs(1);
/// The owner's command is stopped after this time. What it printed until then stays.
const OWNER: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(2);

pub fn run() {
    std::panic::set_hook(Box::new(|_| std::process::exit(0)));
    let Some(input) = input() else {
        return;
    };
    let data: Value = serde_json::from_slice(&input).unwrap_or(Value::Null);
    let details = data.is_object().then(|| Details::from_status_line(&data));
    let (done, sent) = mpsc::channel();
    let start = Instant::now();
    // The app gets the details while the owner's command runs, so the line is not late.
    thread::spawn(move || {
        let _ = details.and_then(report);
        let _ = done.send(());
    });
    let _ = show(&data, input);
    // A connection that hangs is left behind: the process ends here.
    let _ = sent.recv_timeout(DEADLINE.saturating_sub(start.elapsed()));
}

/// All of the standard input. The owner's command gets the same bytes.
fn input() -> Option<Vec<u8>> {
    let (done, read) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if io::stdin().lock().read_to_end(&mut bytes).is_ok() {
            let _ = done.send(bytes);
        }
    });
    read.recv_timeout(INPUT).ok()
}

/// Gives `None` when there is nobody to send the details to.
fn report(details: Details) -> Option<()> {
    let session = env::var(SESSION_ENV).ok()?.parse().ok()?;
    let update = Update { session, details };
    socket::send(&crate::notify::address()?, &update.to_line(), DEADLINE).ok()
}

/// Runs the owner's own status line command with `input`. Its output goes straight to
/// Claude Code, byte for byte. With no command of the owner, nothing is shown.
fn show(data: &Value, input: Vec<u8>) -> Option<()> {
    let folder = |path| {
        data.pointer(path)
            .and_then(Value::as_str)
            .map(PathBuf::from)
    };
    let project = folder("/workspace/project_dir").or_else(|| folder("/cwd"));
    let project = project.or_else(|| env::current_dir().ok());
    let config = statusline::config_dir();
    let setting = statusline::owner(config.as_deref(), project.as_deref())?;
    let mut shell = shell(statusline::command(&setting)?);
    let mut child = shell.stdin(Stdio::piped()).spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    // A command that does not read its input must not hold this program.
    thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let end = Instant::now() + OWNER;
    while child.try_wait().ok()?.is_none() {
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        thread::sleep(POLL);
    }
    Some(())
}

/// The owner's shell with `command`, as the wrapper of the Step 2.5 spike ran it.
#[cfg(not(windows))]
fn shell(command: &str) -> Command {
    let named = env::var_os("SHELL").filter(|shell| !shell.is_empty());
    let mut shell = Command::new(named.unwrap_or_else(|| "/bin/sh".into()));
    shell.arg("-c").arg(command);
    shell
}

#[cfg(windows)]
fn shell(command: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut shell = Command::new("cmd");
    shell.arg("/C").raw_arg(command);
    shell
}
