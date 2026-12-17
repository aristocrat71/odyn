#![cfg(unix)]

//! These tests run the owner's real login shell, as the app does.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use odyn_core::launch::{self, StartFailure};
use odyn_core::{Exit, Session, Size};

const SIZE: Size = Size { rows: 24, cols: 80 };
const TIMEOUT: Duration = Duration::from_secs(30);

/// Runs `program` through the login shell and returns its output and its exit.
fn run(program: &str, folder: &Path) -> (String, Exit) {
    run_with(program, &[], folder)
}

fn run_with(program: &str, args: &[&str], folder: &Path) -> (String, Exit) {
    let command = launch::in_login_shell(program, args, folder).unwrap();
    let (out_tx, output) = mpsc::channel();
    let (exit_tx, exit) = mpsc::channel();
    let on_output = move |bytes| {
        let _ = out_tx.send(bytes);
    };
    let on_exit = move |exit| {
        let _ = exit_tx.send(exit);
    };
    let _session = Session::start(command, SIZE, on_output, on_exit).unwrap();
    let exit = exit.recv_timeout(TIMEOUT).unwrap();
    let bytes: Vec<u8> = output.try_iter().flatten().collect();
    (String::from_utf8_lossy(&bytes).into_owned(), exit)
}

#[test]
fn a_program_that_is_not_installed_is_reported_as_not_found() {
    let (_, exit) = run("odyn-no-such-program", &std::env::temp_dir());
    assert_eq!(exit, Exit { code: Some(127) });
    assert_eq!(launch::start_failure(exit), Some(StartFailure::NotFound));
}

#[test]
fn the_program_runs_in_the_chosen_folder() {
    let folder = std::env::temp_dir().canonicalize().unwrap();
    let (output, exit) = run("pwd", &folder);
    assert_eq!(exit, Exit { code: Some(0) });
    assert_eq!(launch::start_failure(exit), None);
    assert!(output.contains(folder.to_str().unwrap()), "{output}");
}

#[test]
fn the_program_gets_odyn_as_its_terminal() {
    let (output, _) = run("env", &std::env::temp_dir());
    assert!(output.contains("TERM_PROGRAM=odyn"), "{output}");
    assert!(!output.contains("KITTY_WINDOW_ID="), "{output}");
}

#[test]
fn a_missing_folder_is_an_error_before_anything_starts() {
    let folder = std::env::temp_dir().join("odyn-no-such-folder");
    let error = launch::in_login_shell("pwd", &[], &folder).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(error.to_string().contains("odyn-no-such-folder"));
}

#[test]
fn each_argument_reaches_the_program_as_one_word() {
    let args = ["a b", "it's", "say \"hi\"", "$HOME;`id`", "", "--plain"];
    let (output, exit) = run_with(
        "printf",
        &[&["[%s]"], &args[..]].concat(),
        &std::env::temp_dir(),
    );
    assert_eq!(exit, Exit { code: Some(0) });
    let want = "[a b][it's][say \"hi\"][$HOME;`id`][][--plain]";
    assert!(output.contains(want), "{output}");
}

#[test]
fn a_terminal_shell_starts_in_its_folder_and_ends_with_its_own_code() {
    let folder = std::env::temp_dir().join(format!("odyn-shell-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let command = launch::shell(&folder).unwrap();
    let (out_tx, output) = mpsc::channel();
    let (exit_tx, exit) = mpsc::channel();
    let on_output = move |bytes| {
        let _ = out_tx.send(bytes);
    };
    let on_exit = move |exit| {
        let _ = exit_tx.send(exit);
    };
    let session = Session::start(command, SIZE, on_output, on_exit).unwrap();
    session
        .write(b"echo at-$(basename \"$PWD\"); exit 3\r")
        .unwrap();
    let exit: Exit = exit.recv_timeout(TIMEOUT).unwrap();
    let bytes: Vec<u8> = output.try_iter().flatten().collect();
    let _ = std::fs::remove_dir_all(&folder);
    let name = folder.file_name().unwrap().to_string_lossy();
    assert!(String::from_utf8_lossy(&bytes).contains(&format!("at-{name}")));
    assert_eq!(exit.code, Some(3));
}

#[test]
fn a_terminal_shell_in_a_missing_folder_is_refused() {
    let folder = std::env::temp_dir().join("odyn-no-such-folder");
    let error = launch::shell(&folder).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}
