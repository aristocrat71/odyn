//! What the engine does without a model file. These run on every machine.

use odyn_core::audio::wav;
use odyn_core::speech::{SpeechEngine, SpeechError};
use odyn_speech::TranscribeCpp;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("odyn-speech-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(name)
}

#[test]
fn a_missing_model_file_is_said_with_its_path() {
    let path = scratch("no-such-model.gguf");
    let mut engine = TranscribeCpp::new(&path);
    assert_eq!(engine.load(), Err(SpeechError::NoModel(path.clone())));
    assert!(!engine.is_loaded());
    let said = SpeechError::NoModel(path.clone()).to_string();
    assert!(said.contains(path.to_str().unwrap()), "{said}");
}

#[test]
fn a_file_that_is_no_model_does_not_load() {
    let path = scratch("not-a-model.gguf");
    std::fs::write(&path, b"this is not a GGUF file").unwrap();
    let mut engine = TranscribeCpp::new(&path);
    assert!(matches!(engine.load(), Err(SpeechError::Load(_))));
    assert!(!engine.is_loaded());
}

#[test]
fn nothing_is_transcribed_before_the_model_is_loaded() {
    let mut engine = TranscribeCpp::new(scratch("unused.gguf"));
    assert_eq!(
        engine.transcribe(&[0.0; 16_000]),
        Err(SpeechError::NotLoaded)
    );
    engine.unload();
    assert!(!engine.is_loaded());
}

#[test]
fn a_sound_file_at_another_rate_is_refused_before_the_model_is_asked() {
    let mut engine = TranscribeCpp::new(scratch("unused.gguf"));
    let path = scratch("at-8-khz.wav");
    wav::write(&path, &[0; 800], 8_000).unwrap();
    let refused = engine.transcribe_file(&path).unwrap_err();
    assert_eq!(refused, SpeechError::Sound("8000 Hz, not 16000 Hz".into()));
    let missing = engine.transcribe_file(&scratch("no-such.wav")).unwrap_err();
    assert!(matches!(missing, SpeechError::Sound(_)));
}

#[test]
fn the_engine_can_move_to_another_thread_as_a_trait_object() {
    let engine: Box<dyn SpeechEngine> = Box::new(TranscribeCpp::new(scratch("unused.gguf")));
    let loaded = std::thread::spawn(move || engine.is_loaded());
    assert!(!loaded.join().unwrap());
}
