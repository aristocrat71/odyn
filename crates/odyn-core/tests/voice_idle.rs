//! When the app's speech engine gives the model's memory back, with a stand-in model and
//! a clock that the test moves. No test waits for real minutes.

use odyn_core::speech::voice::Voice;
use odyn_core::speech::{SpeechEngine, SpeechError};
use std::path::Path;
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const IDLE: Duration = Duration::from_secs(5 * 60);
const MINUTE: Duration = Duration::from_secs(60);

type Log = Arc<Mutex<Vec<&'static str>>>;
/// Two meeting points: the engine is inside the slow call, and it may go on.
type Slow = Arc<(Barrier, Barrier)>;

#[derive(Default)]
struct Fake {
    loaded: bool,
    log: Log,
    /// The call that waits for the test, "hear" or "unload", with where they meet.
    slow: Option<(&'static str, Slow)>,
}

impl Fake {
    fn did(&self, what: &'static str) {
        self.log.lock().unwrap().push(what);
        if let Some((_, slow)) = self.slow.as_ref().filter(|(call, _)| *call == what) {
            slow.0.wait();
            slow.1.wait();
        }
    }
}

impl SpeechEngine for Fake {
    fn load(&mut self) -> Result<(), SpeechError> {
        if !self.loaded {
            self.did("load");
        }
        self.loaded = true;
        Ok(())
    }

    fn is_loaded(&self) -> bool {
        self.loaded
    }

    fn transcribe(&mut self, _: &[f32]) -> Result<String, SpeechError> {
        if !self.loaded {
            return Err(SpeechError::NotLoaded);
        }
        self.did("hear");
        Ok("words".into())
    }

    fn unload(&mut self) {
        self.did("unload");
        self.loaded = false;
    }
}

/// A clock that stands still until the test moves it.
#[derive(Clone)]
struct Clock(Arc<Mutex<Instant>>);

impl Clock {
    fn pass(&self, time: Duration) {
        *self.0.lock().unwrap() += time;
    }
}

fn voice(slow: Option<&'static str>) -> (Arc<Voice>, Clock, Log, Slow) {
    let clock = Clock(Arc::new(Mutex::new(Instant::now())));
    let (log, now) = (Log::default(), clock.clone());
    let meet: Slow = Arc::new((Barrier::new(2), Barrier::new(2)));
    let (kept, slow) = (log.clone(), slow.map(|call| (call, meet.clone())));
    let make = move |_: &Path| -> Box<dyn SpeechEngine> {
        let (log, slow) = (kept.clone(), slow.clone());
        Box::new(Fake {
            log,
            slow,
            ..Fake::default()
        })
    };
    let voice = Voice::with_clock(make, move || *now.0.lock().unwrap());
    (Arc::new(voice), clock, log, meet)
}

fn hear(voice: &Voice) -> String {
    voice.hear(Path::new("a.gguf"), &[0.5; 16_000]).unwrap()
}

#[test]
fn the_model_unloads_after_the_idle_time_and_loads_again_at_the_next_use() {
    let (voice, clock, log, _) = voice(None);
    hear(&voice);
    clock.pass(IDLE - Duration::from_secs(1));
    assert!(!voice.rest(IDLE));
    assert!(voice.is_loaded());
    clock.pass(Duration::from_secs(1));
    assert!(voice.rest(IDLE));
    assert!(!voice.is_loaded());
    // Nothing is left to unload, however long it stays unused.
    clock.pass(IDLE * 10);
    assert!(!voice.rest(IDLE));
    assert_eq!(hear(&voice), "words");
    assert!(voice.is_loaded());
    let did = ["load", "hear", "unload", "load", "hear"];
    assert_eq!(*log.lock().unwrap(), did);
}

#[test]
fn each_use_starts_the_idle_time_again() {
    let (voice, clock, log, _) = voice(None);
    hear(&voice);
    for _ in 0..3 {
        clock.pass(IDLE - MINUTE);
        assert!(!voice.rest(IDLE));
        hear(&voice);
    }
    clock.pass(IDLE - MINUTE);
    voice.warm(Path::new("a.gguf")).unwrap();
    clock.pass(IDLE - MINUTE);
    assert!(!voice.rest(IDLE));
    assert_eq!(
        log.lock()
            .unwrap()
            .iter()
            .filter(|did| **did == "load")
            .count(),
        1
    );
}

#[test]
fn the_model_can_load_before_the_recording_is_there() {
    let (voice, _, log, _) = voice(None);
    voice.warm(Path::new("a.gguf")).unwrap();
    assert!(voice.is_loaded());
    hear(&voice);
    assert_eq!(*log.lock().unwrap(), ["load", "hear"]);
}

#[test]
fn the_model_is_not_unloaded_while_a_recording_becomes_text() {
    let (voice, clock, log, meet) = voice(Some("hear"));
    let hearing = thread::spawn({
        let voice = voice.clone();
        move || hear(&voice)
    });
    meet.0.wait();
    // The model is at work, and its last use was long ago by the clock.
    clock.pass(IDLE * 2);
    let resting = thread::spawn({
        let voice = voice.clone();
        move || voice.rest(IDLE)
    });
    thread::sleep(Duration::from_millis(50));
    assert!(!resting.is_finished());
    meet.1.wait();
    assert_eq!(hearing.join().unwrap(), "words");
    assert!(!resting.join().unwrap());
    assert!(voice.is_loaded());
    assert_eq!(*log.lock().unwrap(), ["load", "hear"]);
}

#[test]
fn a_recording_that_comes_during_an_unload_still_becomes_text() {
    let (voice, clock, log, meet) = voice(Some("unload"));
    voice.warm(Path::new("a.gguf")).unwrap();
    clock.pass(IDLE);
    let resting = thread::spawn({
        let voice = voice.clone();
        move || voice.rest(IDLE)
    });
    meet.0.wait();
    let hearing = thread::spawn({
        let voice = voice.clone();
        move || hear(&voice)
    });
    meet.1.wait();
    assert!(resting.join().unwrap());
    assert_eq!(hearing.join().unwrap(), "words");
    assert!(voice.is_loaded());
    assert_eq!(*log.lock().unwrap(), ["load", "unload", "load", "hear"]);
}
