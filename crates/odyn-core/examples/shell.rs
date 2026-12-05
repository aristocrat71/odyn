//! Starts the default shell in a PTY and passes this terminal's keys and output through.
//! Run it with `cargo run -p odyn-core --example shell`, and type `exit` to leave.

use std::io::{self, Read, Write};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use crossterm::terminal;
use odyn_core::{CommandBuilder, Exit, Pty, Size};

fn main() -> io::Result<()> {
    let mut pty = Pty::spawn(CommandBuilder::new_default_prog(), terminal_size()?)?;

    let mut output = pty.reader()?;
    thread::spawn(move || {
        let mut stdout = io::stdout();
        let mut buf = [0; 4096];
        while let Ok(n @ 1..) = output.read(&mut buf) {
            if stdout
                .write_all(&buf[..n])
                .and_then(|()| stdout.flush())
                .is_err()
            {
                break;
            }
        }
    });

    let (tx, keys) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = [0; 1024];
        while let Ok(n @ 1..) = io::stdin().read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    // Raw mode sends every key, Ctrl+C too, to the shell instead of acting on it here.
    terminal::enable_raw_mode()?;
    let result = pass_through(&mut pty, &keys);
    terminal::disable_raw_mode()?;
    println!("\r\nThe shell ended with {:?}.", result?);
    Ok(())
}

fn pass_through(pty: &mut Pty, keys: &Receiver<Vec<u8>>) -> io::Result<Exit> {
    let mut size = terminal_size()?;
    loop {
        if let Some(exit) = pty.try_wait()? {
            return Ok(exit);
        }
        if let Ok(bytes) = keys.recv_timeout(Duration::from_millis(20)) {
            pty.write(&bytes)?;
        }
        let now = terminal_size()?;
        if now != size {
            pty.resize(now)?;
            size = now;
        }
    }
}

fn terminal_size() -> io::Result<Size> {
    let (cols, rows) = terminal::size()?;
    Ok(Size { rows, cols })
}
