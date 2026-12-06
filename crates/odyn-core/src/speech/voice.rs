//! The one speech engine that the app holds. It turns a recording into text, and looks
//! after the engine itself: which model, when it loads and unloads, and sound that is too long.

use super::{SpeechEngine, SpeechError};
use crate::audio::{SPEECH_RATE, split};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Makes an engine for a model file. Nothing is loaded yet.
pub type Maker = Box<dyn Fn(&Path) -> Box<dyn SpeechEngine> + Send + Sync>;
/// The time now. A test gives its own, to pass minutes without a wait.
pub type Clock = Box<dyn Fn() -> Instant + Send + Sync>;

struct Held {
    /// The engine, with the model file it was made for.
    engine: Option<(PathBuf, Box<dyn SpeechEngine>)>,
    /// When the model was last loaded or asked for text.
    used: Instant,
}

pub struct Voice {
    make: Maker,
    clock: Clock,
    /// One use at a time holds this: a load, a recording that becomes text, or an unload.
    held: Mutex<Held>,
}

impl Voice {
    pub fn new(make: impl Fn(&Path) -> Box<dyn SpeechEngine> + Send + Sync + 'static) -> Self {
        Self::with_clock(make, Instant::now)
    }

    pub fn with_clock(
        make: impl Fn(&Path) -> Box<dyn SpeechEngine> + Send + Sync + 'static,
        clock: impl Fn() -> Instant + Send + Sync + 'static,
    ) -> Self {
        let engine = None;
        let used = clock();
        Self {
            make: Box::new(make),
            clock: Box::new(clock),
            held: Mutex::new(Held { engine, used }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The loaded engine for `model`. Another `model` replaces the engine.
    fn loaded<'a>(
        &self,
        held: &'a mut Held,
        model: &Path,
    ) -> Result<&'a mut Box<dyn SpeechEngine>, SpeechError> {
        if held.engine.as_ref().is_some_and(|(path, _)| path != model) {
            held.engine = None;
        }
        let make = || (model.into(), (self.make)(model));
        let (_, engine) = held.engine.get_or_insert_with(make);
        engine.load()?;
        held.used = (self.clock)();
        Ok(engine)
    }

    /// Loads the model before the recording is there, so that the text comes sooner.
    pub fn warm(&self, model: &Path) -> Result<(), SpeechError> {
        self.loaded(&mut self.held(), model).map(|_| ())
    }

    /// The text of a recording (one channel, 16 kHz), as the model at `model` hears it.
    /// The model loads if it is not loaded, and stays until `rest` unloads it.
    pub fn hear(&self, model: &Path, samples: &[f32]) -> Result<String, SpeechError> {
        let mut held = self.held();
        let engine = self.loaded(&mut held, model)?;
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
        held.used = (self.clock)();
        Ok(text)
    }

    /// Unloads the model when it was not used for `idle`. True when this call unloaded it.
    /// It waits for a recording that becomes text now, and that recording counts as a use.
    pub fn rest(&self, idle: Duration) -> bool {
        let mut held = self.held();
        let now = (self.clock)();
        let Held { engine, used } = &mut *held;
        match engine {
            Some((_, engine)) if engine.is_loaded() && now.duration_since(*used) >= idle => {
                engine.unload();
                true
            }
            _ => false,
        }
    }

    pub fn is_loaded(&self) -> bool {
        let held = self.held();
        let engine = held.engine.as_ref();
        engine.is_some_and(|(_, engine)| engine.is_loaded())
    }
}
