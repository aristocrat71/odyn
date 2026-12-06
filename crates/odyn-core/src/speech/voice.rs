//! The one speech engine that the app holds. It turns a recording into text, and looks
//! after the engine itself: which model, when it loads, and sound that is too long.

use super::{SpeechEngine, SpeechError};
use crate::audio::{SPEECH_RATE, split};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// Makes an engine for a model file. Nothing is loaded yet.
pub type Maker = Box<dyn Fn(&Path) -> Box<dyn SpeechEngine> + Send + Sync>;

pub struct Voice {
    make: Maker,
    /// The engine, with the model file it was made for. One recording at a time uses it.
    engine: Mutex<Option<(PathBuf, Box<dyn SpeechEngine>)>>,
}

impl Voice {
    pub fn new(make: impl Fn(&Path) -> Box<dyn SpeechEngine> + Send + Sync + 'static) -> Self {
        Self {
            make: Box::new(make),
            engine: Mutex::new(None),
        }
    }

    /// The text of a recording (one channel, 16 kHz), as the model at `model` hears it.
    /// The model loads at the first use and stays. Another `model` replaces the engine.
    pub fn hear(&self, model: &Path, samples: &[f32]) -> Result<String, SpeechError> {
        let mut held = self.engine.lock().unwrap_or_else(PoisonError::into_inner);
        if held.as_ref().is_some_and(|(path, _)| path != model) {
            *held = None;
        }
        let (_, engine) = held.get_or_insert_with(|| (model.into(), (self.make)(model)));
        engine.load()?;
        let whole = engine.longest().map(|longest| {
            let samples = longest.as_secs_f64() * f64::from(SPEECH_RATE);
            samples as usize
        });
        let mut text = String::new();
        // A model with a limit would drop the end of a longer sound, with no error.
        for part in split::parts(samples, whole.unwrap_or(0)) {
            let heard = engine.transcribe(part)?;
            if !text.is_empty() && !heard.is_empty() {
                text.push(' ');
            }
            text.push_str(&heard);
        }
        Ok(text)
    }

    pub fn is_loaded(&self) -> bool {
        let held = self.engine.lock().unwrap_or_else(PoisonError::into_inner);
        held.as_ref().is_some_and(|(_, engine)| engine.is_loaded())
    }
}
