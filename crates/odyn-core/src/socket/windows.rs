//! The named pipe. Its name is taken once: a second listener on the same name fails.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use interprocess::local_socket::traits::{Listener as _, Stream as _};
use interprocess::local_socket::{self as pipe, GenericFilePath, ListenerOptions, ToFsName};

use super::{Service, answer, exchange};

/// Listens until it is dropped.
pub struct Listener {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    /// Listens at the pipe `path` (`\\.\pipe\<name>`) and gives each message to `handler`.
    /// When another Odyn listens there, the error kind is `AddrInUse`.
    pub fn bind(
        path: &Path,
        handler: impl Fn(&[u8]) -> Result<(), String> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        Self::serve(path, Service::status(handler))
    }

    /// Listens at the pipe `path` and answers each message with the line that `handler` gives.
    pub fn bind_control(
        path: &Path,
        handler: impl Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        Self::serve(path, Service::control(handler))
    }

    fn serve(path: &Path, service: Service) -> io::Result<Self> {
        let name = path.to_fs_name::<GenericFilePath>()?;
        let listener = ListenerOptions::new().name(name).create_sync();
        // Windows refuses a second first instance of a pipe with "access denied".
        let listener = listener.map_err(|error| match error.kind() {
            io::ErrorKind::PermissionDenied => io::ErrorKind::AddrInUse.into(),
            _ => error,
        })?;
        let stop = Arc::new(AtomicBool::new(false));
        let (stopped, service) = (stop.clone(), Arc::new(service));
        let thread = thread::spawn(move || serve(&listener, &stopped, &service));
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
        let _ = connect(&self.path);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A pipe has no read timeout, so each connection has a thread: a silent one blocks no other.
fn serve(listener: &pipe::Listener, stop: &AtomicBool, service: &Arc<Service>) {
    loop {
        let stream = listener.accept();
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            thread::sleep(Duration::from_millis(50));
            continue;
        };
        let service = service.clone();
        thread::spawn(move || answer(stream, &service));
    }
}

fn connect(path: &Path) -> io::Result<pipe::Stream> {
    pipe::Stream::connect(path.to_fs_name::<GenericFilePath>()?)
}

/// Sends one message to the listener at `path` and gives its answer line. A pipe has
/// no timeout, so the caller must stop waiting by itself.
pub fn ask(path: &Path, message: &[u8], _timeout: Duration) -> io::Result<Vec<u8>> {
    exchange(connect(path)?, message)
}
