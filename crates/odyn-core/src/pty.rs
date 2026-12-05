//! Runs one program in a pseudo-terminal (PTY), so the program behaves as if a
//! person used it in a real terminal.

use std::io::{self, Read, Write};

use portable_pty::{Child, MasterPty, PtySize, native_pty_system};

pub use portable_pty::CommandBuilder;

/// The size of the terminal, in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub rows: u16,
    pub cols: u16,
}

impl From<Size> for PtySize {
    fn from(size: Size) -> Self {
        PtySize {
            rows: size.rows,
            cols: size.cols,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

/// How the program ended. `code` is `None` when a signal killed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    pub code: Option<i32>,
}

/// One program running in its own PTY. Dropping it stops the program.
pub struct Pty {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    exit: Option<Exit>,
}

impl Pty {
    /// Starts `command` in a new PTY of the given size.
    pub fn spawn(command: CommandBuilder, size: Size) -> io::Result<Self> {
        let pair = native_pty_system()
            .openpty(size.into())
            .map_err(io::Error::other)?;
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(io::Error::other)?;
        // Our copy of the child's end must close, or reads never see the end of output.
        drop(pair.slave);
        let writer = pair.master.take_writer().map_err(io::Error::other)?;
        Ok(Self {
            master: pair.master,
            writer,
            child,
            exit: None,
        })
    }

    /// A blocking reader for the program's output. It ends when the program ends.
    pub fn reader(&self) -> io::Result<Box<dyn Read + Send>> {
        self.master.try_clone_reader().map_err(io::Error::other)
    }

    /// Sends bytes to the program, as if they were typed.
    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.writer.write_all(bytes)?;
        self.writer.flush()
    }

    /// Changes the terminal size. The program gets told about the change.
    pub fn resize(&self, size: Size) -> io::Result<()> {
        self.master.resize(size.into()).map_err(io::Error::other)
    }

    /// The operating system's id for the program.
    pub fn pid(&self) -> Option<u32> {
        self.child.process_id()
    }

    /// Returns how the program ended, or `None` if it still runs.
    pub fn try_wait(&mut self) -> io::Result<Option<Exit>> {
        if self.exit.is_none() {
            self.exit = self.child.try_wait()?.map(to_exit);
        }
        Ok(self.exit)
    }

    /// Blocks until the program ends.
    pub fn wait(&mut self) -> io::Result<Exit> {
        if self.exit.is_none() {
            self.exit = Some(to_exit(self.child.wait()?));
        }
        Ok(self.exit.unwrap())
    }

    /// Stops the program and waits for it, so no process is left behind.
    pub fn stop(&mut self) -> io::Result<Exit> {
        // Never signal a finished child: the system can reuse its pid.
        if self.try_wait()?.is_none() {
            self.child.kill()?;
        }
        self.wait()
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn to_exit(status: portable_pty::ExitStatus) -> Exit {
    let code = match status.signal() {
        Some(_) => None,
        None => Some(status.exit_code() as i32),
    };
    Exit { code }
}
