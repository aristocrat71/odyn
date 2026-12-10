//! Encodes a command for a session as a bracketed paste: text that the terminal
//! marks as pasted, so a new line inside it does not submit the command early.

const START: &str = "\x1b[200~";
const END: &str = "\x1b[201~";

/// The bytes that give `text` to the program as one paste.
pub fn paste_bytes(text: &str) -> Vec<u8> {
    // A terminal sends a pasted line break as a carriage return.
    let mut body = text.replace("\r\n", "\r").replace('\n', "\r");
    // Removing one end marker can join the two halves of another, so repeat.
    while body.contains(END) {
        body = body.replace(END, "");
    }
    format!("{START}{body}{END}").into_bytes()
}

/// The bytes that give `text` to the program as one paste and then press Enter.
pub fn command_bytes(text: &str) -> Vec<u8> {
    let mut bytes = paste_bytes(text);
    bytes.push(b'\r');
    bytes
}

/// A file path as a terminal types it for a dropped file, so a shell reads it as one word.
pub fn escape_path(path: &str) -> String {
    if cfg!(windows) {
        return format!("\"{path}\"");
    }
    let plain = |c: char| c.is_alphanumeric() || "/._-+=:@%,".contains(c);
    let mut escaped = String::with_capacity(path.len());
    for c in path.chars() {
        if !plain(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// The paste for dropped files: each path escaped, with a space after it and no Enter.
/// A path with a control character is left out. `None` when no path is left.
pub fn dropped_paths_bytes<S: AsRef<str>>(paths: &[S]) -> Option<Vec<u8>> {
    let text: String = paths
        .iter()
        .map(AsRef::as_ref)
        .filter(|path| !path.is_empty() && !path.contains(char::is_control))
        .map(|path| escape_path(path) + " ")
        .collect();
    (!text.is_empty()).then(|| paste_bytes(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(text: &str) -> String {
        String::from_utf8(command_bytes(text)).unwrap()
    }

    #[test]
    fn wraps_the_text_and_presses_enter() {
        assert_eq!(encoded("ls -la"), "\x1b[200~ls -la\x1b[201~\r");
    }

    #[test]
    fn keeps_several_lines_in_one_paste() {
        assert_eq!(
            encoded("one\ntwo\r\nthree"),
            "\x1b[200~one\rtwo\rthree\x1b[201~\r"
        );
    }

    #[test]
    fn keeps_text_that_is_not_ascii() {
        assert_eq!(encoded("héllo 你好"), "\x1b[200~héllo 你好\x1b[201~\r");
    }

    #[test]
    fn the_text_cannot_end_the_paste_early() {
        assert_eq!(encoded("a\x1b[201~b"), "\x1b[200~ab\x1b[201~\r");
        assert_eq!(encoded("a\x1b[20\x1b[201~1~b"), "\x1b[200~ab\x1b[201~\r");
    }

    #[cfg(unix)]
    #[test]
    fn a_dropped_path_is_escaped_like_a_shell_word() {
        assert_eq!(escape_path("/tmp/shot-1.png"), "/tmp/shot-1.png");
        assert_eq!(
            escape_path("/Users/o/Screen Shot (1) 'a'.png"),
            r"/Users/o/Screen\ Shot\ \(1\)\ \'a\'.png"
        );
        assert_eq!(escape_path("/tmp/a$b&c\\d.png"), r"/tmp/a\$b\&c\\d.png");
        assert_eq!(escape_path("/tmp/图 片.png"), r"/tmp/图\ 片.png");
    }

    #[cfg(unix)]
    #[test]
    fn dropped_files_arrive_as_one_paste_with_no_enter() {
        let bytes = dropped_paths_bytes(&["/tmp/a b.png", "/tmp/c.jpg"]).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "\x1b[200~/tmp/a\\ b.png /tmp/c.jpg \x1b[201~"
        );
    }

    #[test]
    fn a_dropped_path_with_a_control_character_is_left_out() {
        assert_eq!(
            dropped_paths_bytes(&["/tmp/a\x1b[201~.png", "/tmp/b\n.png"]),
            None
        );
        assert_eq!(dropped_paths_bytes::<&str>(&[]), None);
    }
}
