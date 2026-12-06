//! The speech engine of the app: one, for the model file that the configuration file names.
//! It runs on this machine. What it hears is given to the page and never logged.

use crate::mic::Mic;
use odyn_core::audio::SHORTEST_HOLD;
use odyn_core::config::Config;
use odyn_core::speech::SpeechError;
use odyn_core::speech::voice::Voice;
use odyn_speech::TranscribeCpp;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// How often the idle time is looked at. An unload can be this late.
const CHECK: Duration = Duration::from_secs(5);

/// The engine that the app holds. No model is loaded before the first recording.
pub fn voice() -> Voice {
    Voice::new(|model| Box::new(TranscribeCpp::new(model)))
}

/// Odyn's data folder, with the configuration file and the folder of the models.
pub fn data(app: &AppHandle) -> Result<PathBuf, String> {
    let data = app.path().app_data_dir();
    data.map_err(|error| format!("Odyn found no folder for its data: {error}"))
}

/// The text of a recording, by the model of `config`. An error is a sentence for the owner.
pub fn hear(app: &AppHandle, config: &Config, samples: &[f32]) -> Result<String, String> {
    let data = data(app)?;
    let heard = app.state::<Voice>().hear(&config.model(&data), samples);
    heard.map_err(|error| match error {
        SpeechError::NoModel(_) => config.missing_model(&data),
        other => format!("{other} You can still type."),
    })
}

/// Loads the model while the owner still speaks, so that only the text waits for a cold
/// model. A problem is not said here: the release finds it again and says it.
pub fn warm(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        // A tap records nothing, so it does not take the model's memory.
        thread::sleep(SHORTEST_HOLD);
        if !app.state::<Mic>().is_open() {
            return;
        }
        let Ok(data) = data(&app) else { return };
        if let Ok(config) = Config::read(&data) {
            let _ = app.state::<Voice>().warm(&config.model(&data));
        }
    });
}

/// Starts the thread that unloads the model after the idle time of the configuration file.
pub fn rest_when_idle(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(CHECK);
            let voice = app.state::<Voice>();
            if !voice.is_loaded() || app.state::<Mic>().is_open() {
                continue;
            }
            // A file that cannot be read gives the default. A recording reports the file.
            let config = data(&app).and_then(|data| Config::read(&data));
            if let Some(idle) = config.unwrap_or_default().speech_idle() {
                voice.rest(idle);
            }
        }
    });
}
