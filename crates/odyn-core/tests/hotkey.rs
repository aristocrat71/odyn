//! The talk hotkey as the configuration file names it. No test takes a real hotkey.

use odyn_core::hotkey::{DEFAULT, Hotkey, is_wayland};

fn parsed(text: &str) -> Hotkey {
    Hotkey::parse(text).unwrap().unwrap()
}

#[test]
fn the_default_is_alt_shift_space() {
    let hotkey = parsed(DEFAULT);
    assert!(hotkey.alt && hotkey.shift && !hotkey.ctrl && !hotkey.cmd);
    assert_eq!(hotkey.key, "Space");
    assert_eq!(hotkey.accelerator(), "Alt+Shift+Space");
    assert_eq!(hotkey.label(true), "⌥⇧Space");
    assert_eq!(hotkey.label(false), "Alt+Shift+Space");
}

#[test]
fn names_are_read_in_any_case_and_any_order_of_modifiers() {
    for text in ["ctrl+alt+k", " Alt + CONTROL + K ", "Option+Control+k"] {
        assert_eq!(parsed(text).accelerator(), "Control+Alt+K", "{text}");
    }
    for text in [
        "Cmd+Shift+F5",
        "shift+command+f5",
        "Win+Shift+F5",
        "Super+Shift+F5",
    ] {
        let hotkey = parsed(text);
        assert_eq!(hotkey.accelerator(), "Shift+Super+F5", "{text}");
        assert_eq!(hotkey.label(true), "⇧⌘F5", "{text}");
        assert_eq!(hotkey.label(false), "Shift+Super+F5", "{text}");
    }
    assert_eq!(parsed("Ctrl+Alt+Shift+Cmd+9").label(true), "⌃⌥⇧⌘9");
    assert_eq!(parsed("Ctrl+F24").key, "F24");
}

#[test]
fn off_turns_the_hotkey_off() {
    assert_eq!(Hotkey::parse("off"), Ok(None));
    assert_eq!(Hotkey::parse(" OFF "), Ok(None));
}

#[test]
fn a_key_that_cannot_be_held_as_a_hotkey_is_refused_with_a_sentence() {
    let refused = [
        ("Space", "needs Ctrl, Alt or Cmd"),
        ("Shift+Space", "needs Ctrl, Alt or Cmd"),
        ("K", "needs Ctrl, Alt or Cmd"),
        ("Ctrl+Alt", "names no key"),
        ("Ctrl+", "a key is missing"),
        ("Ctrl++K", "a key is missing"),
        ("", "a key is missing"),
        ("Ctrl+K+Alt", "must come last"),
        ("Ctrl+K+J", "must come last"),
        ("Ctrl+Enter", "does not know the key \"ENTER\""),
        ("Ctrl+F25", "does not know the key \"F25\""),
        ("Ctrl+F0", "does not know the key \"F0\""),
        ("Ctrl+F01", "does not know the key \"F01\""),
        ("Ctrl+MediaPlayPause", "does not know the key"),
        ("Ctrl+é", "does not know the key"),
        ("Ctrl Alt Space", "does not know the key"),
    ];
    for (text, why) in refused {
        let said = Hotkey::parse(text).unwrap_err();
        assert!(said.contains(why), "{text}: {said}");
        assert!(said.contains(&format!("\"{text}\"")), "{text}: {said}");
        assert!(said.contains(DEFAULT), "{text}: {said}");
    }
}

#[test]
fn a_wayland_session_is_known_by_its_environment() {
    assert!(is_wayland(Some("wayland"), Some("wayland-0")));
    assert!(is_wayland(Some("Wayland"), None));
    assert!(is_wayland(None, Some("wayland-0")));
    assert!(is_wayland(Some("tty"), Some("wayland-1")));
    assert!(!is_wayland(Some("x11"), None));
    // An X11 session can still have the variable of a nested Wayland compositor.
    assert!(!is_wayland(Some("x11"), Some("wayland-0")));
    assert!(!is_wayland(None, None));
    assert!(!is_wayland(Some(""), Some(" ")));
}
