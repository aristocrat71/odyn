//! The speech engine of the app: one, for the model file that the configuration file names.
//! It runs on this machine. What it hears is given to the page and never logged.

use odyn_core::config::Config;
use odyn_core::speech::SpeechError;
use odyn_core::speech::voice::Voice;
use odyn_speech::TranscribeCpp;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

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
