//! One running session: a program in a PTY whose output arrives through a callback,
//! in batches. This is what the app holds for each terminal pane.

use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::paste;
use crate::pty::{CommandBuilder, Exit, Pty, Size};

/// A batch is sent when the output pauses this long, or when it reaches `BATCH_MAX`.
const QUIET: Duration = Duration::from_millis(2);
const BATCH_MAX: usize = 64 * 1024;
const EXIT_POLL: Duration = Duration::from_millis(20);

/// The owner's default shell, started as a login shell in the home folder.
pub fn default_shell() -> CommandBuilder {
    let mut command = CommandBuilder::new_default_prog();
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "odyn");
    // An app started from Finder has no locale, and the shell then breaks UTF-8 text.
    let has_locale = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .any(|key| command.get_env(key).is_some_and(|value| !value.is_empty()));
    if cfg!(target_os = "macos") && !has_locale {
        command.env("LANG", "en_US.UTF-8");
    }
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
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                if tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });

        let watched = Arc::clone(&pty);
        thread::spawn(move || {
            forward(chunks, on_output);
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
fn forward(chunks: Receiver<Vec<u8>>, mut on_output: impl FnMut(Vec<u8>)) {
    while let Ok(mut batch) = chunks.recv() {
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
