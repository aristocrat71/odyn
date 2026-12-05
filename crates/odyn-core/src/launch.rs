//! Builds the commands that Odyn starts in a pane, with the environment that a
//! terminal gives to its programs.

use std::io;
use std::path::Path;

use serde::Serialize;

use crate::pty::{CommandBuilder, Exit};

/// The exit codes of a shell that could not find, or could not run, a program.
const NOT_FOUND: i32 = 127;
const NOT_RUNNABLE: i32 = 126;

/// Variables that describe the terminal Odyn itself was started from, by prefix.
const FOREIGN_PREFIXES: &[&str] = &[
    "KITTY_",
    "ITERM_",
    "WEZTERM_",
    "ALACRITTY_",
    "GHOSTTY_",
    "KONSOLE_",
    "GNOME_TERMINAL_",
    "VSCODE_",
    "WARP_",
    "WT_",
    "VTE_",
    "TMUX",
    "ZELLIJ",
];

/// The same, by full name. The last two say "you run inside Claude Code".
const FOREIGN_NAMES: &[&str] = &[
    "TERM_PROGRAM_VERSION",
    "TERM_SESSION_ID",
    "TERMINFO",
    "TERMINAL_EMULATOR",
    "LC_TERMINAL",
    "LC_TERMINAL_VERSION",
    "COLORFGBG",
    "WINDOWID",
    "STY",
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
];

/// True for a variable that a program in the pane must not inherit.
pub fn is_foreign(name: &str) -> bool {
    FOREIGN_NAMES.contains(&name) || FOREIGN_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// Makes `command` see Odyn as its terminal, and no other terminal.
pub fn terminal_env(command: &mut CommandBuilder) {
    let foreign: Vec<String> = command
        .iter_full_env_as_str()
        .map(|(name, _)| name.to_string())
        .filter(|name| is_foreign(name))
        .collect();
    for name in foreign {
        command.env_remove(name);
    }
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
}

/// The owner's login shell: `$SHELL`, else the entry in the password database.
pub fn login_shell() -> String {
    let shell = CommandBuilder::new_default_prog().get_shell();
    let named = std::env::var_os("SHELL").is_some_and(|shell| !shell.is_empty());
    // portable-pty answers /bin/sh when it finds no shell. macOS logs in with zsh.
    if cfg!(target_os = "macos") && !named && shell == "/bin/sh" {
        return "/bin/zsh".into();
    }
    shell
}

/// One word of a shell command. A word with a space or a quote goes in single quotes.
pub fn quote(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-./:=@%+,".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        return word.to_string();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// Runs `program` with `args` in `folder` through the login shell. The shell reads the
/// owner's start files first, so the program gets the same `PATH` as in a terminal.
pub fn in_login_shell(program: &str, args: &[&str], folder: &Path) -> io::Result<CommandBuilder> {
    // portable-pty starts in the home folder, without an error, if the folder is missing.
    if !folder.is_dir() {
        let message = format!("The folder {} does not exist.", folder.display());
        return Err(io::Error::new(io::ErrorKind::NotFound, message));
    }
    let mut command = CommandBuilder::new(login_shell());
    if cfg!(windows) {
        command.args(["/c", program]);
        command.args(args);
    } else {
        let program = quote(program);
        let words: Vec<String> = args.iter().map(|arg| quote(arg)).collect();
        // A terminal's shell is a login shell (-l) and interactive (-i). Both read start files.
        let run = format!(
            "command -v {program} >/dev/null 2>&1 || exit {NOT_FOUND}; exec {program} {}",
            words.join(" ")
        );
        command.args(["-l", "-i", "-c", &run]);
    }
    command.cwd(folder);
    terminal_env(&mut command);
    Ok(command)
}

/// Claude Code, started in `folder`. `settings` is a settings file with Odyn's hooks.
pub fn claude(folder: &Path, settings: Option<&Path>) -> io::Result<CommandBuilder> {
    let settings = settings.map(|path| path.to_string_lossy());
    let args: Vec<&str> = settings
        .iter()
        .flat_map(|path| ["--settings", path])
        .collect();
    in_login_shell("claude", &args, folder)
}

/// Why the shell could not start the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartFailure {
    NotFound,
    NotRunnable,
}

/// Reads the exit of a command from `in_login_shell`: did the program start at all?
pub fn start_failure(exit: Exit) -> Option<StartFailure> {
    match exit.code {
        Some(NOT_FOUND) => Some(StartFailure::NotFound),
        Some(NOT_RUNNABLE) => Some(StartFailure::NotRunnable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_the_variables_of_another_terminal() {
        let foreign = [
            "KITTY_WINDOW_ID",
            "KITTY_PID",
            "ITERM_SESSION_ID",
            "WEZTERM_PANE",
            "ALACRITTY_SOCKET",
            "GHOSTTY_RESOURCES_DIR",
            "VTE_VERSION",
            "TERM_PROGRAM_VERSION",
            "TERM_SESSION_ID",
            "TERMINFO",
            "TMUX_PANE",
            "CLAUDECODE",
        ];
        let mut command = CommandBuilder::new("/bin/sh");
        for name in foreign {
            command.env(name, "1");
        }
        command.env("TERM_PROGRAM", "kitty");
        command.env("ODYN_TEST_KEEP", "1");
        terminal_env(&mut command);
        for name in foreign {
            assert_eq!(command.get_env(name), None, "{name} is still set");
        }
        assert_eq!(command.get_env("ODYN_TEST_KEEP").unwrap(), "1");
        assert_eq!(command.get_env("TERM_PROGRAM").unwrap(), "odyn");
        assert_eq!(command.get_env("TERM").unwrap(), "xterm-256color");
    }

    #[test]
    fn reads_a_failed_start_from_the_exit_code() {
        let failure = |code| start_failure(Exit { code });
        assert_eq!(failure(Some(127)), Some(StartFailure::NotFound));
        assert_eq!(failure(Some(126)), Some(StartFailure::NotRunnable));
        assert_eq!(failure(Some(0)), None);
        assert_eq!(failure(Some(1)), None);
        assert_eq!(failure(None), None);
    }

    #[test]
    fn quotes_a_word_only_when_the_shell_would_change_it() {
        assert_eq!(quote("claude"), "claude");
        assert_eq!(quote("--settings"), "--settings");
        assert_eq!(quote("/opt/odyn/s.json"), "/opt/odyn/s.json");
        assert_eq!(quote(""), "''");
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), r"'it'\''s'");
        assert_eq!(quote("$HOME;`id`"), "'$HOME;`id`'");
    }

    #[test]
    fn claude_gets_the_settings_file_as_one_quoted_word() {
        let folder = std::env::temp_dir();
        let file = Path::new("/Users/o/Library/Application Support/odyn/s.json");
        let with = claude(&folder, Some(file)).unwrap();
        let script = with
            .get_argv()
            .last()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if cfg!(unix) {
            let want = "exec claude --settings '/Users/o/Library/Application Support/odyn/s.json'";
            assert!(script.ends_with(want), "{script}");
            assert!(script.starts_with("command -v claude >"), "{script}");
        }
        let without = claude(&folder, None).unwrap();
        let script = without
            .get_argv()
            .last()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(!script.contains("--settings"), "{script}");
    }

    #[test]
    fn keeps_variables_that_only_look_similar() {
        for name in ["PATH", "TERM", "LANG", "EDITOR", "CLAUDE_CODE_USE_BEDROCK"] {
            assert!(!is_foreign(name), "{name} would be removed");
        }
    }
}
