#![cfg(unix)]

use std::fs::{self, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use odyn_core::SessionId;
use odyn_core::notice::MAX_BYTES;
use odyn_core::socket::{Listener, send};

const TIMEOUT: Duration = Duration::from_secs(2);

/// A folder of its own for one test, with a short name: a socket path is at most 104 bytes.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let id = SessionId::generate().to_string();
        Self(std::env::temp_dir().join(format!("odyn-{}", &id[24..])))
    }

    fn socket(&self) -> PathBuf {
        self.0.join("run/odyn.sock")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Seen = Arc<Mutex<Vec<String>>>;

/// A listener that keeps each message, and refuses the message "bad".
fn listen(folder: &Folder) -> io::Result<(Listener, Seen)> {
    let seen = Seen::default();
    let keep = seen.clone();
    let listener = Listener::bind(&folder.socket(), move |message| {
        let text = String::from_utf8_lossy(message).into_owned();
        keep.lock().unwrap().push(text.clone());
        if text == "bad" {
            return Err("not\ngood".into());
        }
        Ok(())
    })?;
    Ok((listener, seen))
}

fn mode(path: &std::path::Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_message_reaches_the_handler_and_a_refusal_comes_back_with_its_reason() {
    let folder = Folder::new();
    let (_listener, seen) = listen(&folder).unwrap();

    send(&folder.socket(), b"one", TIMEOUT).unwrap();
    let refused = send(&folder.socket(), b"bad", TIMEOUT).unwrap_err();
    assert_eq!(refused.to_string(), "error: not good");
    send(&folder.socket(), b"two", TIMEOUT).unwrap();
    assert_eq!(*seen.lock().unwrap(), ["one", "bad", "two"]);
}

#[test]
fn a_line_that_is_too_long_or_never_ends_is_refused_and_the_next_one_is_served() {
    let folder = Folder::new();
    let (_listener, seen) = listen(&folder).unwrap();

    let long = vec![b'x'; MAX_BYTES + 1];
    assert!(send(&folder.socket(), &long, TIMEOUT).is_err());

    let mut silent = UnixStream::connect(folder.socket()).unwrap();
    silent.write_all(b"no line end").unwrap();
    let start = Instant::now();
    let mut reply = String::new();
    silent.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("error: "), "{reply}");
    assert!(start.elapsed() < TIMEOUT);

    send(&folder.socket(), &long[..MAX_BYTES], TIMEOUT).unwrap();
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn only_the_owner_can_use_the_socket_and_its_folder() {
    let folder = Folder::new();
    let (listener, _) = listen(&folder).unwrap();
    assert_eq!(mode(&folder.socket()), 0o600);
    assert_eq!(mode(folder.socket().parent().unwrap()), 0o700);
    drop(listener);
    assert!(!folder.socket().exists());

    let open = folder.socket().parent().unwrap().to_path_buf();
    fs::set_permissions(&open, Permissions::from_mode(0o755)).unwrap();
    let refused = listen(&folder).err().unwrap();
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(mode(&open), 0o755);
}

#[test]
fn a_second_listener_does_not_take_the_socket_of_the_first() {
    let folder = Folder::new();
    let (_first, seen) = listen(&folder).unwrap();

    let second = listen(&folder).err().unwrap();
    assert_eq!(second.kind(), io::ErrorKind::AddrInUse);
    send(&folder.socket(), b"still here", TIMEOUT).unwrap();
    assert_eq!(*seen.lock().unwrap(), ["still here"]);
}

#[test]
fn a_socket_file_that_nobody_listens_on_is_replaced_and_another_file_is_not() {
    let folder = Folder::new();
    drop(listen(&folder).unwrap());
    // Dropping a plain listener leaves its file, as an Odyn that was killed does.
    drop(UnixListener::bind(folder.socket()).unwrap());
    assert!(folder.socket().exists());
    assert!(send(&folder.socket(), b"one", TIMEOUT).is_err());

    let (listener, seen) = listen(&folder).unwrap();
    send(&folder.socket(), b"one", TIMEOUT).unwrap();
    assert_eq!(*seen.lock().unwrap(), ["one"]);
    drop(listener);

    fs::write(folder.socket(), "a note").unwrap();
    let refused = listen(&folder).err().unwrap();
    assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(folder.socket()).unwrap(), "a note");
}

#[test]
fn a_listener_without_the_lock_keeps_its_socket() {
    let folder = Folder::new();
    drop(listen(&folder).unwrap());
    let other = UnixListener::bind(folder.socket()).unwrap();

    let refused = listen(&folder).err().unwrap();
    assert_eq!(refused.kind(), io::ErrorKind::AddrInUse);
    assert!(folder.socket().exists());
    drop(other);
}
