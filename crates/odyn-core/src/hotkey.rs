//! The talk hotkey: the keys that the owner holds in any app to talk to Odyn. The
//! configuration file names them, as in "Alt+Shift+Space".

/// The keys when the configuration file names none.
pub const DEFAULT: &str = "Alt+Shift+Space";
/// The value that turns the hotkey off.
pub const OFF: &str = "off";

/// The modifier keys and the one key that are held together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// ⌘ on macOS, the Windows key, Super on Linux.
    pub cmd: bool,
    /// "Space", a letter "A" to "Z", a digit "0" to "9", or "F1" to "F24".
    pub key: String,
}

impl Hotkey {
    /// Reads the configuration value. `None`: the owner turned the hotkey off. An error
    /// is a sentence for the owner.
    pub fn parse(text: &str) -> Result<Option<Self>, String> {
        if text.trim().eq_ignore_ascii_case(OFF) {
            return Ok(None);
        }
        let wrong = |why: &str| {
            format!(
                "The talk hotkey \"{text}\" cannot be used: {why}. Write it like \"{DEFAULT}\": \
                 Ctrl, Alt, Shift or Cmd, then one key (Space, a letter, a digit, or F1 to F24). \
                 \"{OFF}\" turns it off."
            )
        };
        let mut hotkey = Self {
            ctrl: false,
            alt: false,
            shift: false,
            cmd: false,
            key: String::new(),
        };
        for part in text.split('+').map(|part| part.trim().to_ascii_uppercase()) {
            if !hotkey.key.is_empty() {
                return Err(wrong("the one key must come last"));
            }
            match part.as_str() {
                "CTRL" | "CONTROL" => hotkey.ctrl = true,
                "ALT" | "OPTION" => hotkey.alt = true,
                "SHIFT" => hotkey.shift = true,
                "CMD" | "COMMAND" | "SUPER" | "WIN" | "META" => hotkey.cmd = true,
                "SPACE" => hotkey.key = "Space".into(),
                _ if is_key(&part) => hotkey.key = part,
                "" => return Err(wrong("a key is missing")),
                _ => return Err(wrong(&format!("Odyn does not know the key \"{part}\""))),
            }
        }
        if hotkey.key.is_empty() {
            return Err(wrong(
                "it names no key to hold with Ctrl, Alt, Shift or Cmd",
            ));
        }
        // With Shift alone or with no modifier, the key would no longer type its sign.
        if !(hotkey.ctrl || hotkey.alt || hotkey.cmd) {
            return Err(wrong(
                "it needs Ctrl, Alt or Cmd, or the key could not be typed",
            ));
        }
        Ok(Some(hotkey))
    }

    fn parts(&self, names: [&str; 4]) -> Vec<String> {
        let held = [self.ctrl, self.alt, self.shift, self.cmd];
        let held = names.iter().zip(held).filter(|(_, held)| *held);
        held.map(|(name, _)| name.to_string()).collect()
    }

    /// The hotkey in the spelling that the global shortcut plugin reads.
    pub fn accelerator(&self) -> String {
        let mut parts = self.parts(["Control", "Alt", "Shift", "Super"]);
        parts.push(self.key.clone());
        parts.join("+")
    }

    /// The hotkey as the interface shows it: "⌥⇧Space" on macOS, "Alt+Shift+Space" elsewhere.
    pub fn label(&self, mac: bool) -> String {
        if mac {
            return self.parts(["⌃", "⌥", "⇧", "⌘"]).concat() + &self.key;
        }
        let mut parts = self.parts(["Ctrl", "Alt", "Shift", "Super"]);
        parts.push(self.key.clone());
        parts.join("+")
    }
}

/// True for a letter, a digit, or F1 to F24, in capitals.
fn is_key(part: &str) -> bool {
    let function = part.strip_prefix('F').and_then(|n| n.parse::<u8>().ok());
    let one = part.len() == 1 && part.chars().all(|c| c.is_ascii_alphanumeric());
    one || function.is_some_and(|n| (1..=24).contains(&n) && !part.starts_with("F0"))
}

/// True in a Wayland session on Linux, from `XDG_SESSION_TYPE` and `WAYLAND_DISPLAY`.
/// Wayland gives an app no keys while another app is in front.
pub fn is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    match session_type.map(str::trim) {
        Some(kind) if kind.eq_ignore_ascii_case("wayland") => true,
        Some(kind) if kind.eq_ignore_ascii_case("x11") => false,
        _ => wayland_display.is_some_and(|display| !display.trim().is_empty()),
    }
}
