//! `odyn statusline`: Claude Code runs it as its status line command. It sends the folder,
//! the git branch, the model and the context use to the app, which shows them above the
//! pane. It prints nothing, so Claude Code draws no line, and it always exits with 0.

use std::env;
use std::io::{self, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use odyn_core::details::{Details, Update};
use odyn_core::notice::SESSION_ENV;
use odyn_core::socket;
use serde_json::Value;

/// All the time that git and the app get, together.
const DEADLINE: Duration = Duration::from_millis(300);
/// Claude Code writes the data at once. Input that does not end sends nothing.
const INPUT: Duration = Duration::from_secs(1);

pub fn run() {
    std::panic::set_hook(Box::new(|_| std::process::exit(0)));
    let Some(input) = input() else {
        return;
    };
    let data: Value = serde_json::from_slice(&input).unwrap_or(Value::Null);
    if !data.is_object() {
        return;
    }
    let (done, sent) = mpsc::channel();
    thread::spawn(move || {
        let mut details = Details::from_status_line(&data);
        details.branch = details.folder.as_deref().and_then(branch);
        let _ = report(details);
        let _ = done.send(());
    });
    // A git or a connection that hangs is left behind: the process ends here.
    let _ = sent.recv_timeout(DEADLINE);
}

/// All of the standard input.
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

/// The branch of the git checkout at `folder`, else its short commit. `None` outside git.
fn branch(folder: &str) -> Option<String> {
    let git = |args: &[&str]| {
        let mut git = Command::new("git");
        git.args(["-C", folder, "--no-optional-locks"]).args(args);
        let out = git.stderr(Stdio::null()).output().ok()?;
        let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
        (out.status.success() && !name.is_empty()).then_some(name)
    };
    git(&["symbolic-ref", "--short", "HEAD"]).or_else(|| git(&["rev-parse", "--short", "HEAD"]))
}

/// Gives `None` when there is nobody to send the details to.
fn report(details: Details) -> Option<()> {
    let session = env::var(SESSION_ENV).ok()?.parse().ok()?;
    let update = Update { session, details };
    socket::send(&crate::notify::address()?, &update.to_line(), DEADLINE).ok()
}
