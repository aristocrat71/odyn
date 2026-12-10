//! One running session: a program in a PTY whose output arrives through a callback,
//! in batches. This is what the app holds for each terminal pane.

use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::launch;
use crate::paste;
use crate::pty::{CommandBuilder, Exit, Pty, Size};

/// A batch is sent when the output pauses this long, or when it reaches `BATCH_MAX`.
const QUIET: Duration = Duration::from_millis(2);
const BATCH_MAX: usize = 64 * 1024;
const EXIT_POLL: Duration = Duration::from_millis(20);
/// How long the output must stay quiet after the program ended, where no end of output comes.
const SETTLE: Duration = Duration::from_millis(100);

/// The owner's default shell, started as a login shell in the home folder.
pub fn default_shell() -> CommandBuilder {
    let mut command = CommandBuilder::new_default_prog();
    launch::terminal_env(&mut command);
    command
}

/// A program in a PTY. Dropping the session stops the program.
pub struct Session {
    pty: Arc<Mutex<Pty>>,
}

impl Session {
    /// Starts `command`. `on_output` gets the output bytes in order, on another thread.
    /// `on_exit` runs once, after the last output, when the program has ended.
    pub fn start(
        command: CommandBuilder,
        size: Size,
        on_output: impl FnMut(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Exit) + Send + 'static,
    ) -> io::Result<Self> {
        let pty = Pty::spawn(command, size)?;
        let mut reader = pty.reader()?;
        let pty = Arc::new(Mutex::new(pty));

        let (tx, chunks) = mpsc::channel();
        thread::spawn(move || {
            let mut buf = [0; 16 * 1024];
            // Keep reading when nobody listens: closing a Windows PTY can wait for its output.
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                let _ = tx.send(buf[..n].to_vec());
            }
        });

        let watched = Arc::clone(&pty);
        thread::spawn(move || {
            // A Windows PTY keeps its output open after the program ends, so ask the program.
            let ended = || cfg!(windows) && matches!(lock(&watched).try_wait(), Ok(Some(_)));
            forward(chunks, on_output, ended);
            on_exit(wait_for_exit(&watched));
        });
        Ok(Self { pty })
    }

    /// Sends bytes to the program, as if they were typed.
    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        lock(&self.pty).write(bytes)
    }

    /// Sends `text` as one bracketed paste, then presses Enter.
    pub fn send_command(&self, text: &str) -> io::Result<()> {
        self.write(&paste::command_bytes(text))
    }

    /// Types the paths of dropped files, as one paste with no Enter.
    pub fn drop_paths(&self, paths: &[String]) -> io::Result<()> {
        match paste::dropped_paths_bytes(paths) {
            Some(bytes) => self.write(&bytes),
            None => Ok(()),
        }
    }

    pub fn resize(&self, size: Size) -> io::Result<()> {
        lock(&self.pty).resize(size)
    }

    pub fn pid(&self) -> Option<u32> {
        lock(&self.pty).pid()
    }

    /// Stops the program and waits for it, so no process is left behind.
    pub fn stop(&self) -> io::Result<Exit> {
        lock(&self.pty).stop()
    }
}

impl Drop for Session {
    // The output thread also holds the PTY, so it would not stop by itself.
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn lock(pty: &Mutex<Pty>) -> MutexGuard<'_, Pty> {
    pty.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Joins chunks that arrive close together, so fast output costs few callbacks.
/// Returns at the end of the output, or when `ended` says the program is gone and
/// the output has been quiet for `SETTLE`.
fn forward(
    chunks: Receiver<Vec<u8>>,
    mut on_output: impl FnMut(Vec<u8>),
    ended: impl Fn() -> bool,
) {
    let mut wait = EXIT_POLL;
    loop {
        let mut batch = match chunks.recv_timeout(wait) {
            Ok(chunk) => chunk,
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) if wait == SETTLE => return,
            Err(RecvTimeoutError::Timeout) => {
                if ended() {
                    wait = SETTLE;
                }
                continue;
            }
        };
        while batch.len() < BATCH_MAX {
            match chunks.recv_timeout(QUIET) {
                Ok(chunk) => batch.extend(chunk),
                Err(_) => break,
            }
        }
        on_output(batch);
    }
}

/// Output can end a moment before the program does, so this asks until it has ended.
fn wait_for_exit(pty: &Mutex<Pty>) -> Exit {
    loop {
        match lock(pty).try_wait() {
            Ok(Some(exit)) => return exit,
            Ok(None) => {}
            Err(_) => return Exit { code: None },
        }
        thread::sleep(EXIT_POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwarding_ends_when_the_program_is_gone_but_the_output_stays_open() {
        let (tx, chunks) = mpsc::channel();
        tx.send(b"one".to_vec()).unwrap();
        let mut seen = Vec::new();
        forward(chunks, |bytes| seen.extend(bytes), || true);
        assert_eq!(seen, b"one");
        drop(tx);
    }

    #[test]
    fn forwarding_ends_at_the_end_of_the_output() {
        let (tx, chunks) = mpsc::channel();
        tx.send(b"one".to_vec()).unwrap();
        drop(tx);
        let mut seen = Vec::new();
        forward(chunks, |bytes| seen.extend(bytes), || false);
        assert_eq!(seen, b"one");
    }
}
