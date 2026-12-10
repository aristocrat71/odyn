//! The app's speech engine with a stand-in model: when it loads, which model it holds,
//! and what it does with sound that is longer than the model takes.

use odyn_core::speech::voice::Voice;
use odyn_core::speech::{SpeechEngine, SpeechError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SECOND: usize = 16_000;

/// What the stand-in engines did, in order.
type Log = Arc<Mutex<Vec<String>>>;

/// An engine that hears the name of its model file and the seconds of the sound.
struct Fake {
    model: PathBuf,
    loaded: bool,
    longest: Option<Duration>,
    log: Log,
}

impl SpeechEngine for Fake {
    fn load(&mut self) -> Result<(), SpeechError> {
        if self.model.ends_with("missing.gguf") {
            return Err(SpeechError::NoModel(self.model.clone()));
        }
        if !self.loaded {
            self.log.lock().unwrap().push("load".into());
        }
        self.loaded = true;
        Ok(())
    }

    fn is_loaded(&self) -> bool {
        self.loaded
    }

    fn transcribe(&mut self, samples: &[f32]) -> Result<String, SpeechError> {
        if !self.loaded {
            return Err(SpeechError::NotLoaded);
        }
        let name = self.model.file_stem().unwrap().to_string_lossy();
        let heard = format!("{name}-{}s", samples.len() / SECOND);
        self.log.lock().unwrap().push(heard.clone());
        // A model hears nothing in a part with no sound in it.
        let silent = samples.iter().all(|sample| *sample == 0.0);
        Ok(if silent { String::new() } else { heard })
    }

    fn unload(&mut self) {
        self.loaded = false;
    }

    fn longest(&self) -> Option<Duration> {
        self.longest
    }
}

fn voice(longest: Option<Duration>) -> (Voice, Log) {
    let log = Log::default();
    let kept = log.clone();
    let voice = Voice::new(move |model| {
        Box::new(Fake {
            model: model.into(),
            loaded: false,
            longest,
            log: kept.clone(),
        })
    });
    (voice, log)
}

fn sound(seconds: usize) -> Vec<f32> {
    vec![0.5; seconds * SECOND]
}

#[test]
fn the_model_loads_at_the_first_recording_and_stays() {
    let (voice, log) = voice(None);
    assert!(!voice.is_loaded());
    assert_eq!(voice.hear(Path::new("a.gguf"), &sound(2)).unwrap(), "a-2s");
    assert_eq!(voice.hear(Path::new("a.gguf"), &sound(3)).unwrap(), "a-3s");
    assert!(voice.is_loaded());
    assert_eq!(*log.lock().unwrap(), ["load", "a-2s", "a-3s"]);
}

#[test]
fn another_model_file_replaces_the_engine() {
    let (voice, log) = voice(None);
    voice.hear(Path::new("a.gguf"), &sound(1)).unwrap();
    assert_eq!(voice.hear(Path::new("b.gguf"), &sound(1)).unwrap(), "b-1s");
    assert_eq!(*log.lock().unwrap(), ["load", "a-1s", "load", "b-1s"]);
}

#[test]
fn a_model_with_no_limit_hears_a_long_sound_whole() {
    let (voice, _) = voice(None);
    assert_eq!(
        voice.hear(Path::new("a.gguf"), &sound(60)).unwrap(),
        "a-60s"
    );
}

#[test]
fn a_model_with_a_limit_hears_a_long_sound_in_parts_and_all_of_it() {
    let (voice, log) = voice(Some(Duration::from_secs(30)));
    let heard = voice.hear(Path::new("a.gguf"), &sound(60)).unwrap();
    let parts: Vec<&str> = heard.split(' ').collect();
    assert!((2..=3).contains(&parts.len()), "{heard}");
    let seconds = |part: &&str| part[2..part.len() - 1].parse::<usize>().unwrap();
    assert!(parts.iter().all(|part| seconds(part) <= 30), "{heard}");
    // The parts are whole seconds here only by rounding down, so one second may go.
    assert!(parts.iter().map(seconds).sum::<usize>() >= 58, "{heard}");
    assert_eq!(log.lock().unwrap().len(), 1 + parts.len());
    assert_eq!(
        voice.hear(Path::new("a.gguf"), &sound(30)).unwrap(),
        "a-30s"
    );
}

#[test]
fn a_part_with_no_words_adds_no_space() {
    let (voice, _) = voice(Some(Duration::from_secs(30)));
    let mut long = sound(25);
    long.extend(vec![0.0; 35 * SECOND]);
    let heard = voice.hear(Path::new("a.gguf"), &long).unwrap();
    assert!(!heard.is_empty() && heard == heard.trim() && !heard.contains("  "));
}

#[test]
fn a_missing_model_is_an_error_and_the_next_model_still_works() {
    let (voice, _) = voice(None);
    let missing = Path::new("missing.gguf");
    let refused = voice.hear(missing, &sound(1)).unwrap_err();
    assert_eq!(refused, SpeechError::NoModel(missing.into()));
    assert!(!voice.is_loaded());
    assert_eq!(voice.hear(Path::new("a.gguf"), &sound(1)).unwrap(), "a-1s");
}
