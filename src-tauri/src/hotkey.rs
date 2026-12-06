//! The talk hotkey: held in any app, it does what the talk key does in Odyn. This file
//! takes the keys from the system and reports them. The page decides what a press does.

use crate::speech;
use odyn_core::config::{self, Config};
use odyn_core::hotkey::{self, Hotkey};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// The event that tells the page that the hotkey went down or up.
const EVENT: &str = "talk-hotkey";

/// What the page shows of the hotkey: its keys when Odyn holds them, or why it does not.
#[derive(Clone, Default, Serialize)]
pub struct Talk {
    label: Option<String>,
    problem: Option<String>,
}

#[derive(Clone, Serialize)]
struct Press {
    down: bool,
    /// True when Odyn's window has the keyboard, so it is in front.
    front: bool,
}

fn problem(sentence: String) -> Talk {
    let problem = Some(sentence);
    Talk {
        problem,
        ..Talk::default()
    }
}

/// Takes the hotkey that the configuration file names. Called once, when Odyn starts.
pub fn take(app: &AppHandle) -> Talk {
    let data = speech::data(app).unwrap_or_default();
    // A file that cannot be read is reported at the first recording. Here it gives the default.
    let config = Config::read(&data).unwrap_or_default();
    let change = format!(
        "Name other keys as \"talk_hotkey\" in {}, or \"{}\" for none, and start Odyn again. \
         Hold Space in Odyn works as before.",
        data.join(config::FILE).display(),
        hotkey::OFF
    );
    let hotkey = match Hotkey::parse(&config.talk_hotkey) {
        Ok(Some(hotkey)) => hotkey,
        Ok(None) => return Talk::default(),
        Err(wrong) => return problem(format!("{wrong} {change}")),
    };
    let label = hotkey.label(cfg!(target_os = "macos"));
    if wayland() {
        return problem(format!(
            "This is a Wayland session. Wayland gives an app no keys while another app is in \
             front, so the talk hotkey {label} is off. It works in an X11 session. {change}"
        ));
    }
    let keys = hotkey.accelerator();
    let held = |app: &AppHandle, state| {
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        let down = state == ShortcutState::Pressed;
        let front = window.is_focused().unwrap_or(false);
        let _ = window.emit(EVENT, Press { down, front });
    };
    let taken = app.global_shortcut();
    match taken.on_shortcut(keys.as_str(), move |app, _, event| held(app, event.state)) {
        Ok(()) => Talk {
            label: Some(label),
            problem: None,
        },
        Err(error) => problem(format!(
            "Odyn could not take {label} as the talk hotkey: {error}. Another app may hold \
             these keys. {change}"
        )),
    }
}

/// Gives the keys back to the system. Called when Odyn quits.
pub fn release(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

fn wayland() -> bool {
    let var = |name| std::env::var(name).ok();
    let (kind, display) = (var("XDG_SESSION_TYPE"), var("WAYLAND_DISPLAY"));
    cfg!(target_os = "linux") && hotkey::is_wayland(kind.as_deref(), display.as_deref())
}

/// The hotkey's keys, or why Odyn does not hold them.
#[tauri::command]
pub fn hotkey_info(talk: State<Talk>) -> Talk {
    talk.inner().clone()
}

/// Brings Odyn's window to the front, also from the Dock or from behind another app.
#[tauri::command]
pub fn window_front(window: WebviewWindow) -> Result<(), String> {
    let shown = window.unminimize().and_then(|()| window.show());
    let front = shown.and_then(|()| window.set_focus());
    front.map_err(|error| format!("Odyn could not come to the front: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri_plugin_global_shortcut::Shortcut;

    // Only the spelling is read here. No test takes a key from the system.
    #[test]
    fn the_plugin_reads_every_key_that_odyn_allows() {
        let letters = ('A'..='Z').chain('0'..='9').map(String::from);
        let named = (1..=24).map(|n| format!("F{n}")).chain(["Space".into()]);
        for key in letters.chain(named) {
            let text = format!("Ctrl+Alt+Shift+Cmd+{key}");
            let keys = Hotkey::parse(&text).unwrap().unwrap().accelerator();
            assert!(keys.parse::<Shortcut>().is_ok(), "{keys}");
        }
        let default = Hotkey::parse(hotkey::DEFAULT).unwrap().unwrap();
        assert!(default.accelerator().parse::<Shortcut>().is_ok());
    }
}
