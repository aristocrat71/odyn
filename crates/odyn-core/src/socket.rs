//! The local sockets between `odyn-cli` and the app: Unix domain sockets on macOS and
//! Linux, named pipes on Windows. One connection carries one line and one answer.
//! The status socket answers `ok` or `error: ...`; the control socket answers with data.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use crate::notice::MAX_BYTES;

#[cfg(unix)]
#[path = "socket/unix.rs"]
mod os;
#[cfg(windows)]
#[path = "socket/windows.rs"]
mod os;

pub use os::{Listener, ask};

/// The variable that holds the address for the programs that Odyn starts.
pub const ADDRESS_ENV: &str = "ODYN_SOCKET";

/// The largest answer of the control socket, in bytes.
pub const MAX_ANSWER: usize = 256 * 1024;

/// Takes one line and gives the answer line, without its line end.
type Handler = Box<dyn Fn(&[u8]) -> Vec<u8> + Send + Sync>;

/// What a listener does with each connection.
struct Service {
    handle: Handler,
    /// The answer to a line that could not be read.
    refuse: fn(String) -> Vec<u8>,
    /// Each connection on its own thread. The status socket serves one at a time, in order.
    /// A pipe has no read timeout, so on Windows each connection always has its own thread.
    #[cfg_attr(windows, allow(dead_code))]
    parallel: bool,
}

impl Service {
    fn status(handler: impl Fn(&[u8]) -> Result<(), String> + Send + Sync + 'static) -> Self {
        let handle = move |line: &[u8]| match handler(line) {
            Ok(()) => b"ok".to_vec(),
            Err(reason) => refusal(reason),
        };
        let (refuse, parallel) = (refusal, false);
        let handle = Box::new(handle);
        Self {
            handle,
            refuse,
            parallel,
        }
    }

    fn control(handler: impl Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static) -> Self {
        let refuse = |reason: String| serde_json::json!({ "error": reason }).to_string().into();
        let handle = Box::new(handler);
        Self {
            handle,
            refuse,
            parallel: true,
        }
    }
}

fn refusal(reason: String) -> Vec<u8> {
    format!("error: {}", reason.replace('\n', " ")).into_bytes()
}

/// The address of the control socket that belongs with the status socket `status`.
pub fn control_address(status: &Path) -> PathBuf {
    if cfg!(windows) {
        let mut name = status.as_os_str().to_os_string();
        name.push("-control");
        return name.into();
    }
    status.with_file_name("odyn-control.sock")
}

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

/// Reads one line of at most `max` bytes, without its line end.
fn read_line(stream: impl Read, max: usize) -> io::Result<Vec<u8>> {
    let mut line = Vec::new();
    let limited = stream.take(max as u64 + 1);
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
fn answer(mut stream: impl Read + Write, service: &Service) {
    let mut reply = match read_line(&mut stream, MAX_BYTES) {
        Ok(line) => (service.handle)(&line),
        Err(error) => (service.refuse)(error.to_string()),
    };
    reply.push(b'\n');
    let _ = stream.write_all(&reply);
}

/// The sender's side: the answer line, without its line end.
fn exchange(mut stream: impl Read + Write, message: &[u8]) -> io::Result<Vec<u8>> {
    stream.write_all(&[message, b"\n"].concat())?;
    read_line(&mut stream, MAX_ANSWER)
}

/// Sends one message to the status listener at `path` and waits for its answer. An error
/// holds the listener's reason when it refused the message.
pub fn send(path: &Path, message: &[u8], timeout: std::time::Duration) -> io::Result<()> {
    let reply = ask(path, message, timeout)?;
    if reply == b"ok" {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&reply).into_owned();
    Err(io::Error::new(io::ErrorKind::InvalidInput, reason))
}
