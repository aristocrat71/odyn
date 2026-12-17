//! The Unix domain socket: a file that only the owner can use, in a folder of the owner.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{Service, answer, exchange};

/// How long the listener gives one connection for its line.
const PATIENCE: Duration = Duration::from_millis(500);

/// Listens until it is dropped. Then it removes the socket file.
pub struct Listener {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Held while this listener lives, so a second Odyn does not take the socket.
    _lock: File,
}

impl Listener {
    /// Listens at `path` and gives each message to `handler`. When another Odyn
    /// listens there, the error kind is `AddrInUse` and nothing is touched.
    pub fn bind(
        path: &Path,
        handler: impl Fn(&[u8]) -> Result<(), String> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        Self::serve(path, Service::status(handler))
    }

    /// Listens at `path` and answers each message with the line that `handler` gives.
    /// Each connection has its own thread, so a slow answer holds up no other.
    pub fn bind_control(
        path: &Path,
        handler: impl Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        Self::serve(path, Service::control(handler))
    }

    fn serve(path: &Path, service: Service) -> io::Result<Self> {
        private_folder(path)?;
        let lock = lock_beside(path)?;
        remove_stale(path)?;
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, Permissions::from_mode(0o600))?;
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, service) = (stop.clone(), Arc::new(service));
        let thread = thread::spawn(move || serve(&listener, &stopped, &service));
        Ok(Self {
            path: path.to_path_buf(),
            stop,
            thread: Some(thread),
            _lock: lock,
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

/// The status socket serves one connection at a time, so events arrive in the order of the hooks.
fn serve(listener: &UnixListener, stop: &AtomicBool, service: &Arc<Service>) {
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
        let patient = Patient { stream, deadline };
        if service.parallel {
            let service = service.clone();
            thread::spawn(move || answer(patient, &service));
        } else {
            answer(patient, service);
        }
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

/// Makes the folder of the socket for the owner only. A folder that is already
/// there is not changed: it is refused when other users can enter it.
fn private_folder(path: &Path) -> io::Result<()> {
    let folder = path.parent().filter(|folder| *folder != Path::new(""));
    let folder = folder.ok_or_else(|| io::Error::other("the socket path has no folder"))?;
    let mut builder = DirBuilder::new();
    builder.recursive(true).mode(0o700).create(folder)?;
    if fs::metadata(folder)?.permissions().mode() & 0o077 != 0 {
        let message = format!("other users can open the folder {}", folder.display());
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, message));
    }
    Ok(())
}

/// Takes the lock file `<path>.lock`. The system frees it when the process ends.
fn lock_beside(path: &Path) -> io::Result<File> {
    let mut name = path.as_os_str().to_os_string();
    name.push(".lock");
    let mut options = OpenOptions::new();
    let file = options.write(true).create(true).mode(0o600).open(name)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(io::ErrorKind::AddrInUse.into()),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Removes the socket file of an Odyn that ended without removing it. The caller holds the lock.
fn remove_stale(path: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    if !meta.file_type().is_socket() {
        let message = format!("{} is not a socket, so it stays", path.display());
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, message));
    }
    if UnixStream::connect(path).is_ok() {
        return Err(io::ErrorKind::AddrInUse.into());
    }
    fs::remove_file(path)
}

/// Sends one message to the listener at `path` and gives its answer line. Each of
/// writing and reading gives up after `timeout`.
pub fn ask(path: &Path, message: &[u8], timeout: Duration) -> io::Result<Vec<u8>> {
    let stream = UnixStream::connect(path)?;
    stream.set_write_timeout(Some(timeout))?;
    stream.set_read_timeout(Some(timeout))?;
    exchange(stream, message)
}
