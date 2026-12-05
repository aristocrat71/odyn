//! `odyn notify`: every hook of the agent runs it. It sends one status event to the
//! app, prints nothing and always exits with 0, also when the app does not run.

use std::env;
use std::io::{self, BufReader};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use odyn_core::notice::{PROJECT_ENV, SESSION_ENV};
use odyn_core::socket::{self, ADDRESS_ENV};
use serde::Deserialize;

use crate::hook::Hook;

/// The agent waits for its hooks, so this is all the time that one hook may take.
const DEADLINE: Duration = Duration::from_millis(300);

pub fn run() {
    // The agent shows the text and the exit code of a hook that fails.
    std::panic::set_hook(Box::new(|_| std::process::exit(0)));
    let (done, wait) = mpsc::channel();
    thread::spawn(move || {
        let _ = report();
        let _ = done.send(());
    });
    // A read or a connection that hangs is left behind: the process ends here.
    let _ = wait.recv_timeout(DEADLINE);
}

/// Where the app listens: the address that Odyn gave, else the one of this user.
pub fn address() -> Option<PathBuf> {
    let named = env::var_os(ADDRESS_ENV).filter(|address| !address.is_empty());
    named.map(PathBuf::from).or_else(socket::default_address)
}

/// Gives `None` when there is nothing to send, or nobody to send it to.
fn report() -> Option<()> {
    let session = env::var(SESSION_ENV).ok()?.parse().ok()?;
    let project = env::var(PROJECT_ENV).ok().and_then(|id| id.parse().ok());
    let address = address()?;
    // Reads one JSON value and does not wait for the end of the input.
    let mut input = serde_json::Deserializer::from_reader(BufReader::new(io::stdin().lock()));
    let hook = Hook::deserialize(&mut input).ok()?;
    let notice = hook.notice(session, project)?;
    socket::send(&address, &notice.to_line(), DEADLINE).ok()
}
