//! The Unix domain socket: a file that only the owner can use.

use std::fs::{self, Permissions};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{Handler, answer, exchange};

/// How long the listener gives one connection for its line.
const PATIENCE: Duration = Duration::from_millis(500);

/// Listens until it is dropped. Then it removes the socket file.
pub struct Listener {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    /// Listens at `path` and gives each message to `handler`.
    pub fn bind(
        path: &Path,
        handler: impl Fn(&[u8]) -> Result<(), String> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, Permissions::from_mode(0o600))?;
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, handler): (_, Handler) = (stop.clone(), Box::new(handler));
        let thread = thread::spawn(move || serve(&listener, &stopped, &handler));
        Ok(Self {
            path: path.to_path_buf(),
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // The thread waits for a connection. This one wakes it.
        let _ = UnixStream::connect(&self.path);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

/// One connection at a time, so the events arrive in the order of the hooks.
fn serve(listener: &UnixListener, stop: &AtomicBool, handler: &Handler) {
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            thread::sleep(Duration::from_millis(50));
            continue;
        };
        let deadline = Instant::now() + PATIENCE;
        let _ = stream.set_write_timeout(Some(PATIENCE));
        answer(Patient { stream, deadline }, handler);
    }
}

/// A stream whose reads all end before one deadline, however slowly the bytes come.
struct Patient {
    stream: UnixStream,
    deadline: Instant,
}

impl Read for Patient {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buffer)
    }
}

impl io::Write for Patient {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// Sends one message to the listener at `path` and waits for its answer. Each of
/// writing and reading gives up after `timeout`.
pub fn send(path: &Path, message: &[u8], timeout: Duration) -> io::Result<()> {
    let stream = UnixStream::connect(path)?;
    stream.set_write_timeout(Some(timeout))?;
    stream.set_read_timeout(Some(timeout))?;
    exchange(stream, message)
}
