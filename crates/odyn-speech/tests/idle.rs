//! A real model through the engine as the app holds it: loaded at the key press, unloaded
//! when idle, loaded again at the next use. Without a model file it says so and passes.

mod common;

use odyn_core::audio::wav;
use odyn_core::speech::voice::Voice;
use odyn_speech::TranscribeCpp;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

const IDLE: Duration = Duration::from_secs(5 * 60);

fn seconds<T>(work: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let done = work();
    (done, start.elapsed().as_secs_f64())
}

/// The first number that this program prints after this text. 0 where the tool is not.
fn number(program: &str, arguments: &[&str], after: &str) -> f64 {
    let out = Command::new(program).args(arguments).output().ok();
    let text = out.map(|out| String::from_utf8_lossy(&out.stdout).into_owned());
    let text = text.unwrap_or_default();
    let number = text
        .split_once(after)
        .and_then(|(_, rest)| rest.split_whitespace().next());
    number
        .and_then(|n| n.trim_end_matches('.').parse().ok())
        .unwrap_or(0.0)
}

/// In MB: the macOS footprint of this process, and what the whole Mac has wired.
fn memory() -> String {
    let (pid, mb) = (std::process::id().to_string(), 1_048_576.0);
    let options = ["-f", "bytes", "--noCategories", "-p", &pid];
    let footprint = number("footprint", &options, "phys_footprint:") / mb;
    let wired =
        number("vm_stat", &[], "Pages wired down:") * number("vm_stat", &[], "page size of");
    format!(
        "footprint {footprint:.0} MB, wired in the machine {:.0} MB",
        wired / mb
    )
}

#[test]
fn a_real_model_unloads_when_idle_and_loads_again() {
    let (models, files) = (common::chosen(), common::fixtures());
    if models.is_empty() || files.is_empty() {
        eprintln!("SKIPPED: no speech model or no recordings.");
        return;
    }
    let sound = wav::read(&files[0]).unwrap().floats();
    for model in &models {
        let now = Arc::new(Mutex::new(Instant::now()));
        let clock = now.clone();
        let voice = Voice::with_clock(
            |model| Box::new(TranscribeCpp::new(model)),
            move || *clock.lock().unwrap(),
        );
        println!("{}", model.file_name().unwrap().to_string_lossy());
        println!("  before the load: {}", memory());
        let (warmed, load) = seconds(|| voice.warm(model));
        warmed.unwrap();
        let (first, text) = seconds(|| voice.hear(model, &sound).unwrap());
        println!("  load {load:.3} s, text {text:.3} s: {}", memory());
        assert!(!first.is_empty());

        assert!(!voice.rest(IDLE));
        *now.lock().unwrap() += IDLE;
        let (rested, unload) = seconds(|| voice.rest(IDLE));
        assert!(rested && !voice.is_loaded());
        // The memory comes back about 2 s after the unload.
        sleep(Duration::from_secs(3));
        println!("  unload {unload:.3} s, 3 s later: {}", memory());

        // A cold model at the release: the load is inside the time to the text.
        let (again, cold) = seconds(|| voice.hear(model, &sound).unwrap());
        println!("  load again with the text {cold:.3} s: {}", memory());
        assert!(voice.is_loaded());
        assert_eq!(again, first);
    }
}
