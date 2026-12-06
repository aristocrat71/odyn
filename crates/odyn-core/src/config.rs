//! Odyn's configuration file: the few values that the owner changes by hand. Odyn reads
//! it at each use, so a change needs no restart, and never writes it.

use crate::hotkey;
use serde::Deserialize;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The file's name, in Odyn's data folder.
pub const FILE: &str = "config.json";
/// The speech model when the file names none. Provisional until the owner picks one (O3).
pub const DEFAULT_MODEL: &str = "parakeet-tdt-0.6b-v3-Q8_0.gguf";
/// A reload takes under half a second, so the model's memory is not held for long.
pub const DEFAULT_IDLE_MINUTES: f64 = 5.0;
/// The folder of the model files, in Odyn's data folder.
const MODELS: &str = "models";
/// The names that `scripts/fetch-model.sh` takes. A model file's name starts with one.
const FETCHED: [&str; 2] = ["moonshine", "parakeet"];

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The GGUF file of the speech model: a name in the folder `models`, or a whole path.
    pub speech_model: String,
    /// Keeps the last recording as a WAV file, to make test recordings. Off: none is saved.
    pub keep_recording: bool,
    /// The keys to hold in any app to talk, such as "Alt+Shift+Space", or "off". Odyn
    /// reads this value once, when it starts.
    pub talk_hotkey: String,
    /// The minutes without a recording after which the speech model leaves the memory.
    /// Parts of a minute are allowed. 0 keeps the model until Odyn quits.
    pub speech_idle_minutes: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            speech_model: DEFAULT_MODEL.into(),
            keep_recording: false,
            talk_hotkey: hotkey::DEFAULT.into(),
            speech_idle_minutes: DEFAULT_IDLE_MINUTES,
        }
    }
}

impl Config {
    /// Reads the file in the data folder. No file gives the defaults. An error is a
    /// sentence for the owner.
    pub fn read(data: &Path) -> Result<Self, String> {
        let path = data.join(FILE);
        let wrong = |why: String| {
            let path = path.display();
            format!("Odyn cannot read {path}: {why}. Correct the file, or remove it.")
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(wrong(error.to_string())),
        };
        let mut config: Self = serde_json::from_str(&text).map_err(|e| wrong(e.to_string()))?;
        if config.speech_model.trim().is_empty() {
            config.speech_model = DEFAULT_MODEL.into();
        }
        if config.talk_hotkey.trim().is_empty() {
            config.talk_hotkey = hotkey::DEFAULT.into();
        }
        if config.speech_idle_minutes < 0.0 {
            config.speech_idle_minutes = DEFAULT_IDLE_MINUTES;
        }
        Ok(config)
    }

    /// How long the speech model stays without a recording. `None`: until Odyn quits.
    pub fn speech_idle(&self) -> Option<Duration> {
        let idle = Duration::try_from_secs_f64(self.speech_idle_minutes * 60.0).ok()?;
        (!idle.is_zero()).then_some(idle)
    }

    /// Where the speech model file is.
    pub fn model(&self, data: &Path) -> PathBuf {
        data.join(MODELS).join(&self.speech_model)
    }

    /// What to tell the owner when the speech model file is not there.
    pub fn missing_model(&self, data: &Path) -> String {
        let name = Path::new(&self.speech_model).file_name();
        let name = name.unwrap_or_default().to_string_lossy();
        let known = FETCHED.iter().find(|known| name.starts_with(**known));
        let get = match known {
            Some(known) => format!("run scripts/fetch-model.sh {known} in the Odyn repository"),
            None => "put the file there".into(),
        };
        format!(
            "The speech model is not on this machine: {}. To use your voice, {get}, or name \
             another model file as \"speech_model\" in {}. You can still type.",
            self.model(data).display(),
            data.join(FILE).display()
        )
    }
}
