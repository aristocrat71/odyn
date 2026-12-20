//! Builds the commands that Odyn starts in a pane, with the environment that a
//! terminal gives to its programs.

use std::io;

use crate::choice::Choice;
use std::path::Path;

use serde::Serialize;

use crate::event::{Event, EventKind};
use crate::pty::{CommandBuilder, Exit};

/// The exit codes of a shell that could not find, or could not run, a program.
const NOT_FOUND: i32 = 127;
const NOT_RUNNABLE: i32 = 126;
/// The longest id of a conversation that Odyn accepts. Claude Code uses 36 characters.
const MAX_ID: usize = 128;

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

/// The owner's login shell, interactive, in `folder`. Refused when the folder is missing.
pub fn shell(folder: &Path) -> io::Result<CommandBuilder> {
    existing(folder)?;
    let mut command = CommandBuilder::new(login_shell());
    if !cfg!(windows) {
        command.arg("-l");
    }
    command.cwd(folder);
    terminal_env(&mut command);
    Ok(command)
}

// portable-pty starts in the home folder, without an error, if the folder is missing.
fn existing(folder: &Path) -> io::Result<()> {
    if folder.is_dir() {
        return Ok(());
    }
    let message = format!("The folder {} does not exist.", folder.display());
    Err(io::Error::new(io::ErrorKind::NotFound, message))
}

/// Runs `program` with `args` in `folder` through the login shell. The shell reads the
/// owner's start files first, so the program gets the same `PATH` as in a terminal.
pub fn in_login_shell(program: &str, args: &[&str], folder: &Path) -> io::Result<CommandBuilder> {
    existing(folder)?;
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
pub fn claude(
    folder: &Path,
    settings: Option<&Path>,
    choice: &Choice,
) -> io::Result<CommandBuilder> {
    claude_with(folder, None, settings, choice, None)
}

/// Claude Code in `folder`, with `task` as its first prompt.
pub fn with_task(
    folder: &Path,
    task: &str,
    settings: Option<&Path>,
    choice: &Choice,
) -> io::Result<CommandBuilder> {
    if task.trim().is_empty() {
        let message = "The task is empty.";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    // cmd.exe reads these signs itself, even inside quotes.
    if cfg!(windows) && task.contains(['"', '&', '|', '<', '>', '^', '%', '!']) {
        let message = "On Windows a task cannot hold \" & | < > ^ % or !.";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    claude_with(folder, None, settings, choice, Some(task))
}

/// True for text that can be the id of a Claude Code conversation: letters, digits, `-`
/// and `_`. It starts with a letter or a digit, so it is never read as an option.
pub fn is_conversation_id(id: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let first = id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
    first && id.len() <= MAX_ID && id.chars().all(plain)
}

/// Claude Code in `folder`, with the conversation `id` continued. Any other text is refused.
pub fn resume(
    folder: &Path,
    id: &str,
    settings: Option<&Path>,
    choice: &Choice,
) -> io::Result<CommandBuilder> {
    if !is_conversation_id(id) {
        let message = "The saved id of the conversation is not an id of Claude Code.";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    claude_with(folder, Some(id), settings, choice, None)
}

fn claude_with(
    folder: &Path,
    conversation: Option<&str>,
    settings: Option<&Path>,
    choice: &Choice,
    task: Option<&str>,
) -> io::Result<CommandBuilder> {
    let settings = settings.map(|path| path.to_string_lossy());
    let mut args: Vec<&str> = conversation
        .iter()
        .flat_map(|id| ["--resume", id])
        .collect();
    args.extend(settings.iter().flat_map(|path| ["--settings", path]));
    args.extend(choice.args());
    // After `--`, a task that starts with a dash is not read as an option.
    args.extend(task.iter().flat_map(|task| ["--", task]));
    in_login_shell("claude", &args, folder)
}

/// The master agent's Claude Code in `folder`: Odyn's settings, its instructions added to
/// the system prompt, and no subagent tool. With `conversation`, that one goes on. With
/// `task`, that is the first prompt. `files` are the settings and the instructions.
pub fn master(
    folder: &Path,
    (settings, instructions): (&Path, &Path),
    conversation: Option<&str>,
    choice: &Choice,
    task: Option<&str>,
) -> io::Result<CommandBuilder> {
    if conversation.is_some_and(|id| !is_conversation_id(id)) {
        let message = "The saved id of the conversation is not an id of Claude Code.";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
    }
    let (settings, instructions) = (settings.to_string_lossy(), instructions.to_string_lossy());
    let mut args: Vec<&str> = conversation
        .iter()
        .flat_map(|id| ["--resume", id])
        .collect();
    args.extend([
        "--settings",
        &settings,
        "--append-system-prompt-file",
        &instructions,
    ]);
    args.extend(["--disallowedTools", "Agent"]);
    args.extend(choice.args());
    args.extend(task.iter().flat_map(|task| ["--", task]));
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

/// Reads the exit of a `resume` command: did Claude Code refuse the conversation? It then
/// ends with an error code, and none of its hooks has run (`heard` is false).
pub fn resume_failed(exit: Exit, heard: bool) -> bool {
    let error = exit.code.is_some_and(|code| code != 0);
    error && !heard && start_failure(exit).is_none()
}

/// Did the program report a hook that shows the conversation began? A refused resume
/// still runs the `SessionEnd` hook, so that one does not count.
pub fn heard(last_event: Option<&Event>) -> bool {
    last_event.is_some_and(|event| !matches!(event.kind, EventKind::SessionEnded { .. }))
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
        let none = Choice::default();
        let folder = std::env::temp_dir();
        let file = Path::new("/Users/o/Library/Application Support/odyn/s.json");
        let with = claude(&folder, Some(file), &none).unwrap();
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
        let without = claude(&folder, None, &none).unwrap();
        let script = without
            .get_argv()
            .last()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(!script.contains("--settings"), "{script}");
    }

    /// The shell script of a command, or its arguments joined on Windows.
    fn script(command: &CommandBuilder) -> String {
        let words = command.get_argv().iter().skip(1);
        let words: Vec<_> = words.map(|word| word.to_string_lossy()).collect();
        words.join(" ")
    }

    #[test]
    fn resume_puts_the_conversation_before_the_quoted_settings_file() {
        let none = Choice::default();
        let folder = std::env::temp_dir();
        let file = Path::new("/Users/o/Library/Application Support/odyn/s.json");
        let id = "5f1c2e0a-93b7-4d6e-8a1f-0c2d3e4f5a6b";
        let with = script(&resume(&folder, id, Some(file), &none).unwrap());
        if cfg!(unix) {
            let want = format!(
                "exec claude --resume {id} --settings '/Users/o/Library/Application Support/odyn/s.json'"
            );
            assert!(with.ends_with(&want), "{with}");
            assert!(with.contains("command -v claude >"), "{with}");
        }
        let without = script(&resume(&folder, id, None, &none).unwrap());
        assert!(
            without.ends_with(&format!("claude --resume {id}")),
            "{without}"
        );
    }

    #[test]
    fn the_chosen_model_and_effort_come_before_the_task() {
        let folder = std::env::temp_dir();
        let choice = Choice::checked(Some("Haiku"), Some("low")).unwrap();
        let started = script(&with_task(&folder, "look", None, &choice).unwrap());
        if cfg!(unix) {
            assert!(
                started.ends_with("claude --model haiku --effort low -- look"),
                "{started}"
            );
        }
        assert!(Choice::checked(Some("gpt"), None).is_err());
        assert!(Choice::checked(None, Some("high; rm")).is_err());
        assert!(Choice::checked(None, None).unwrap().args().is_empty());
    }

    #[test]
    fn a_task_comes_last_after_a_double_dash_as_one_quoted_word() {
        let none = Choice::default();
        let folder = std::env::temp_dir();
        let file = Path::new("/odyn/s.json");
        let task = |task| script(&with_task(&folder, task, Some(file), &none).unwrap());
        if cfg!(unix) {
            let end = "claude --settings /odyn/s.json -- ";
            assert!(task("fix the bug").ends_with(&format!("{end}'fix the bug'")));
            assert!(task("-v").ends_with(&format!("{end}-v")));
            let quoted = task("it's \"done\"; $(id)");
            assert!(
                quoted.ends_with(&format!(r#"{end}'it'\''s "done"; $(id)'"#)),
                "{quoted}"
            );
        }
        for empty in ["", "  \n"] {
            let refused = with_task(&folder, empty, None, &none).unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidInput);
        }
    }

    #[test]
    fn resume_refuses_text_that_is_not_an_id() {
        let none = Choice::default();
        let folder = std::env::temp_dir();
        let long = "a".repeat(129);
        let bad = [
            "",
            "--version",
            "-5f1c",
            "5f1c 2e0a",
            "5f1c;id",
            "$(id)",
            "`id`",
            "a'b",
            "a\"b",
            "a/b",
            "a\nb",
            "5f1c&calc",
            "é",
            &long,
        ];
        for id in bad {
            assert!(!is_conversation_id(id), "{id:?} was accepted");
            let refused = resume(&folder, id, None, &none).unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidInput, "{id:?}");
        }
        for id in ["5f1c2e0a", "5f1c2e0a-claude", "A_b-9", &long[1..]] {
            assert!(is_conversation_id(id), "{id:?} was refused");
        }
    }

    #[test]
    fn a_resume_failed_when_the_program_ends_with_an_error_and_no_hook_ran() {
        let failed = |code, heard| resume_failed(Exit { code }, heard);
        assert!(failed(Some(1), false));
        assert!(!failed(Some(1), true));
        assert!(!failed(Some(0), false));
        assert!(!failed(None, false));
        // The shell found no claude command: that is a failed start, with its own sentence.
        assert!(!failed(Some(127), false));
        assert!(!failed(Some(126), false));
    }

    #[test]
    fn keeps_variables_that_only_look_similar() {
        for name in ["PATH", "TERM", "LANG", "EDITOR", "CLAUDE_CODE_USE_BEDROCK"] {
            assert!(!is_foreign(name), "{name} would be removed");
        }
    }
}
