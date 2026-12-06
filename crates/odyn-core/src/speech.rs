//! The speech engine: sound in, text out. The app knows only this trait, so the model
//! behind it can change. Nothing here names a model or a runtime.

pub mod voice;
pub mod wer;

use crate::audio::{SPEECH_RATE, wav};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Why the speech engine gave no text.
#[derive(Debug, Clone, PartialEq)]
pub enum SpeechError {
    /// The model file is not on this machine.
    NoModel(PathBuf),
    /// The model file is there but did not load. With the runtime's reason.
    Load(String),
    /// `transcribe` was called before `load`, or after `unload`.
    NotLoaded,
    /// The sound is not what the models take. With the reason.
    Sound(String),
    /// The model failed on this sound. With the runtime's reason.
    Failed(String),
}

impl fmt::Display for SpeechError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoModel(path) => write!(f, "The speech model is not at {}.", path.display()),
            Self::Load(why) => write!(f, "The speech model did not load: {why}"),
            Self::NotLoaded => write!(f, "The speech model is not loaded."),
            Self::Sound(why) => write!(f, "The speech model cannot take this sound: {why}"),
            Self::Failed(why) => write!(f, "The speech model failed: {why}"),
        }
    }
}

impl std::error::Error for SpeechError {}

/// A speech model that can be held in memory. One engine is one model file.
pub trait SpeechEngine: Send {
    /// Takes the model into memory. Does nothing when it is there already.
    fn load(&mut self) -> Result<(), SpeechError>;

    fn is_loaded(&self) -> bool;

    /// The text of one recording: one channel at 16 kHz, samples from -1 to 1.
    /// It never loads the model itself: the caller decides when the memory is used.
    fn transcribe(&mut self, samples: &[f32]) -> Result<String, SpeechError>;

    /// Gives the model's memory back. `load` brings it again.
    fn unload(&mut self);

    /// The longest sound that the loaded model hears whole. `None`: it has no limit.
    fn longest(&self) -> Option<Duration> {
        None
    }

    /// The text of a WAV file as Odyn records it: one channel, 16 bits, 16 kHz.
    fn transcribe_file(&mut self, path: &Path) -> Result<String, SpeechError> {
        let sound = wav::read(path).map_err(|e| SpeechError::Sound(e.to_string()))?;
        if sound.rate != SPEECH_RATE {
            let why = format!("{} Hz, not {SPEECH_RATE} Hz", sound.rate);
            return Err(SpeechError::Sound(why));
        }
        self.transcribe(&sound.floats())
    }
}
