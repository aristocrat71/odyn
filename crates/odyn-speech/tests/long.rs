//! A recording longer than a model takes at once, through the engine as the app holds it.
//! The model and the recordings are not in the repository. Without them it says so and passes.

mod common;

use odyn_core::audio::{SPEECH_RATE, wav};
use odyn_core::speech::SpeechEngine;
use odyn_core::speech::voice::Voice;
use odyn_core::speech::wer::{compare, words};
use odyn_speech::TranscribeCpp;

#[test]
fn a_long_recording_comes_back_with_its_end() {
    let (models, files) = (common::chosen(), common::fixtures());
    if models.is_empty() || files.is_empty() {
        eprintln!("SKIPPED: no speech model or no recordings.");
        return;
    }
    let (mut sound, mut said) = (Vec::new(), String::new());
    for file in &files {
        sound.extend(wav::read(file).unwrap().floats());
        said += &std::fs::read_to_string(file.with_extension("txt")).unwrap();
    }
    let seconds = sound.len() as f64 / f64::from(SPEECH_RATE);
    let voice = Voice::new(|model| Box::new(TranscribeCpp::new(model)));
    for model in &models {
        let name = model.file_name().unwrap().to_string_lossy();
        let heard = voice.hear(model, &sound).unwrap();
        let errors = compare(&said, &heard);
        let rate = errors.rate() * 100.0;
        println!("{name}: {seconds:.1} s of sound, word error rate {rate:.1}%");

        // The last recording alone ends with the same words as the long one.
        let mut alone = TranscribeCpp::new(model);
        alone.load().unwrap();
        let last = words(&alone.transcribe_file(files.last().unwrap()).unwrap());
        let end = &last[last.len().saturating_sub(2)..];
        assert!(
            words(&heard).ends_with(end),
            "{name}: the end {end:?} is lost"
        );
        assert!(rate < 50.0, "{name}: word error rate {rate:.1}%");
    }
}
