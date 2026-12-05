//! Builds the commands that Odyn starts in a pane, with the environment that a
//! terminal gives to its programs.

use crate::pty::CommandBuilder;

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
    fn keeps_variables_that_only_look_similar() {
        for name in ["PATH", "TERM", "LANG", "EDITOR", "CLAUDE_CODE_USE_BEDROCK"] {
            assert!(!is_foreign(name), "{name} would be removed");
        }
    }
}
