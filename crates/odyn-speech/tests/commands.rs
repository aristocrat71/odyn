//! The spoken commands through a real model, with the word error rate of the set.
//! The model and the recordings are not in the repository. Without them it says so and passes.

use odyn_core::audio::{SPEECH_RATE, wav};
use odyn_core::speech::SpeechEngine;
use odyn_core::speech::wer::{Errors, compare};
use odyn_speech::TranscribeCpp;
use std::env::var_os;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The model in Odyn's `models` folder. ODYN_SPEECH_MODEL names another GGUF file.
const MODEL: &str = "moonshine-streaming-medium-Q8_0.gguf";
/// Above this, the engine is broken, not only inexact. The real number is in the report.
const CEILING: f64 = 0.5;

/// The folder `models` in Odyn's data folder, as Tauri places it.
fn models() -> Option<PathBuf> {
    let home = || var_os("HOME").map(PathBuf::from);
    let data = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else if cfg!(windows) {
        PathBuf::from(var_os("APPDATA")?)
    } else {
        let xdg = var_os("XDG_DATA_HOME").map(PathBuf::from);
        xdg.or_else(|| Some(home()?.join(".local/share")))?
    };
    Some(data.join("com.mitul.odyn/models"))
}

fn recordings(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let is_wav = |path: &PathBuf| path.extension().is_some_and(|e| e == "wav");
    let mut found: Vec<PathBuf> = entries.map(|e| e.path()).filter(is_wav).collect();
    found.sort();
    found
}

/// `NN.wav` with `NN.txt`: the owner's in `fixtures/commands`, or else `fixtures/synthetic`.
/// ODYN_SPEECH_FIXTURES names another folder.
fn fixtures() -> Vec<PathBuf> {
    if let Some(folder) = var_os("ODYN_SPEECH_FIXTURES") {
        return recordings(Path::new(&folder));
    }
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let own = recordings(&fixtures.join("commands"));
    if own.is_empty() {
        recordings(&fixtures.join("synthetic"))
    } else {
        own
    }
}

#[test]
fn the_spoken_commands_come_back_as_text() {
    let chosen = var_os("ODYN_SPEECH_MODEL").map(PathBuf::from);
    let model = chosen.or_else(|| Some(models()?.join(MODEL)));
    let Some(model) = model.filter(|path| path.is_file()) else {
        eprintln!("SKIPPED: no speech model. Run scripts/fetch-model.sh.");
        return;
    };
    let files = fixtures();
    if files.is_empty() {
        eprintln!("SKIPPED: no recordings. Run scripts/speech-fixtures.sh.");
        return;
    }
    let set = files[0].parent().unwrap().display().to_string();

    let mut engine = TranscribeCpp::new(&model);
    let start = Instant::now();
    engine.load().unwrap();
    let load = start.elapsed().as_secs_f64();
    let mut report = format!("Model: {}\nRecordings: {set}\n", model.display());
    let backend = engine.backend().unwrap_or_default();
    writeln!(report, "Runs on: {backend}. Load: {load:.2} s\n").unwrap();

    let (mut total, mut sound, mut spent) = (Errors::default(), 0.0, 0.0);
    for file in &files {
        let name = file.file_stem().unwrap().to_string_lossy();
        let said = std::fs::read_to_string(file.with_extension("txt"))
            .unwrap_or_else(|_| panic!("{name}.wav has no {name}.txt with what was said"));
        let samples = wav::read(file).unwrap().samples.len();
        let start = Instant::now();
        let heard = engine.transcribe_file(file).unwrap();
        let took = start.elapsed().as_secs_f64();
        let errors = compare(&said, &heard);
        let seconds = samples as f64 / f64::from(SPEECH_RATE);
        let rate = errors.rate() * 100.0;
        writeln!(report, "{name}  said:  {}\n    heard: {heard}", said.trim()).unwrap();
        let (wrong, words) = (errors.wrong, errors.said);
        let line = format!("{wrong} of {words} words wrong ({rate:.0}%)");
        writeln!(
            report,
            "    {line}, {seconds:.1} s of sound in {took:.2} s\n"
        )
        .unwrap();
        total = total + errors;
        sound += seconds;
        spent += took;
    }
    let rate = total.rate() * 100.0;
    let (wrong, words, count) = (total.wrong, total.said, files.len() as f64);
    writeln!(
        report,
        "Word error rate of the set: {rate:.1}% ({wrong} of {words} words)"
    )
    .unwrap();
    let each = spent / count;
    writeln!(
        report,
        "Time: {each:.2} s a recording, {sound:.1} s of sound in {spent:.2} s"
    )
    .unwrap();

    // The model comes back after an unload, and hears the same.
    let first = engine.transcribe_file(&files[0]).unwrap();
    engine.unload();
    assert!(!engine.is_loaded());
    engine.load().unwrap();
    assert_eq!(engine.transcribe_file(&files[0]).unwrap(), first);

    let stem = model.file_stem().unwrap().to_string_lossy();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("speech-{stem}.txt"));
    std::fs::write(&path, &report).unwrap();
    println!("{report}\nThis report is in {}", path.display());
    assert!(total.rate() < CEILING, "word error rate {rate:.1}%");
}
