//! The local socket between `odyn notify` and the app: a Unix domain socket on macOS
//! and Linux, a named pipe on Windows. One connection carries one line and one answer.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;

use crate::notice::MAX_BYTES;

#[cfg(unix)]
#[path = "socket/unix.rs"]
mod os;
#[cfg(windows)]
#[path = "socket/windows.rs"]
mod os;

pub use os::{Listener, send};

/// The variable that holds the address for the programs that Odyn starts.
pub const ADDRESS_ENV: &str = "ODYN_SOCKET";

/// Takes one message and says why it is refused. It runs on the listener's thread.
type Handler = Box<dyn Fn(&[u8]) -> Result<(), String> + Send + Sync>;

/// The address of this user's Odyn when `ODYN_SOCKET` is not set.
pub fn default_address() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    if cfg!(windows) {
        let user = var("USERNAME")?;
        return Some(format!(r"\\.\pipe\odyn-{}", user.to_string_lossy()).into());
    }
    // A socket in the temporary folder would be removed by the system after some days.
    let folder = match var("XDG_RUNTIME_DIR") {
        Some(runtime) => PathBuf::from(runtime).join("odyn"),
        // Its own folder: other apps' folders here, such as an older Odyn's, are open to all.
        None if cfg!(target_os = "macos") => {
            PathBuf::from(var("HOME")?).join("Library/Application Support/odyn/run")
        }
        None => PathBuf::from(var("HOME")?).join(".odyn"),
    };
    Some(folder.join("odyn.sock"))
}

/// Reads one line of at most `MAX_BYTES`, without its line end.
fn read_line(stream: impl Read) -> io::Result<Vec<u8>> {
    let mut line = Vec::new();
    let limited = stream.take(MAX_BYTES as u64 + 1);
    BufReader::new(limited).read_until(b'\n', &mut line)?;
    match line.pop() {
        Some(b'\n') => Ok(line),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "no complete line, or a line that is too long",
        )),
    }
}

/// The listener's side of one connection: one message in, one answer out.
fn answer(mut stream: impl Read + Write, handler: &Handler) {
    let result = match read_line(&mut stream) {
        Ok(line) => handler(&line),
        Err(error) => Err(error.to_string()),
    };
    let reply = match result {
        Ok(()) => "ok\n".to_string(),
        Err(reason) => format!("error: {}\n", reason.replace('\n', " ")),
    };
    let _ = stream.write_all(reply.as_bytes());
}

/// The sender's side: an error holds the listener's reason when it refused the message.
fn exchange(mut stream: impl Read + Write, message: &[u8]) -> io::Result<()> {
    stream.write_all(&[message, b"\n"].concat())?;
    let reply = read_line(&mut stream)?;
    if reply == b"ok" {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&reply).into_owned();
    Err(io::Error::new(io::ErrorKind::InvalidInput, reason))
}
