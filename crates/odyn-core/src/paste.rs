//! Encodes a command for a session as a bracketed paste: text that the terminal
//! marks as pasted, so a new line inside it does not submit the command early.

const START: &str = "\x1b[200~";
const END: &str = "\x1b[201~";

/// The bytes that give `text` to the program as one paste and then press Enter.
pub fn command_bytes(text: &str) -> Vec<u8> {
    // A terminal sends a pasted line break as a carriage return.
    let mut body = text.replace("\r\n", "\r").replace('\n', "\r");
    // Removing one end marker can join the two halves of another, so repeat.
    while body.contains(END) {
        body = body.replace(END, "");
    }
    format!("{START}{body}{END}\r").into_bytes()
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
}
