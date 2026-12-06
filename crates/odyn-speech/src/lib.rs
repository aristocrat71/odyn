//! Odyn's speech engine: transcribe.cpp behind the trait from odyn-core. It reads the kind
//! of model from the GGUF file, so a change of model is a change of path. All on this machine.

use odyn_core::speech::{SpeechEngine, SpeechError};
use std::path::{Path, PathBuf};
use std::sync::Once;
use transcribe_cpp::{Error, Model, RunOptions, Session};

static QUIET: Once = Once::new();

/// A model file, and the model in memory while it is loaded.
#[derive(Debug)]
pub struct TranscribeCpp {
    path: PathBuf,
    // The session holds the model. Dropping it gives the memory back.
    session: Option<Session>,
}

impl TranscribeCpp {
    /// An engine for this GGUF file. Nothing is read until `load`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            session: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where the loaded model computes, "metal" or "cpu" for example.
    pub fn backend(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        Some(session.model().backend())
    }
}

impl SpeechEngine for TranscribeCpp {
    fn load(&mut self) -> Result<(), SpeechError> {
        if self.session.is_some() {
            return Ok(());
        }
        if !self.path.is_file() {
            return Err(SpeechError::NoModel(self.path.clone()));
        }
        // The library writes its progress to stderr unless it is told not to.
        QUIET.call_once(transcribe_cpp::disable_logging);
        let model = Model::load(&self.path).map_err(load_error)?;
        self.session = Some(model.session().map_err(load_error)?);
        Ok(())
    }

    fn is_loaded(&self) -> bool {
        self.session.is_some()
    }

    fn transcribe(&mut self, samples: &[f32]) -> Result<String, SpeechError> {
        let session = self.session.as_mut().ok_or(SpeechError::NotLoaded)?;
        if samples.is_empty() {
            return Ok(String::new());
        }
        let heard = session.run(samples, &RunOptions::default());
        let heard = heard.map_err(|e| SpeechError::Failed(e.to_string()))?;
        Ok(heard.text.trim().to_string())
    }

    fn unload(&mut self) {
        self.session = None;
    }
}

fn load_error(error: Error) -> SpeechError {
    SpeechError::Load(error.to_string())
}
