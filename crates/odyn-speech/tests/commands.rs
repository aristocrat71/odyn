//! The spoken commands through a real model, with the word error rate of the set.
//! The model and the recordings are not in the repository. Without them it says so and passes.

use odyn_core::audio::{SPEECH_RATE, wav};
use odyn_core::speech::SpeechEngine;
use odyn_core::speech::wer::{Errors, compare};
use odyn_speech::TranscribeCpp;
use std::env::var_os;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The two models of the trial, as files in Odyn's `models` folder.
const MODELS: [&str; 2] = [
    "moonshine-streaming-medium-Q8_0.gguf",
    "parakeet-tdt-0.6b-v3-Q8_0.gguf",
];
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

/// ODYN_SPEECH_MODEL is one GGUF file: a path, or a name in `models`. Without it, every
/// model of the trial that is on this machine.
fn chosen() -> Vec<PathBuf> {
    let folder = models().unwrap_or_default();
    let named = var_os("ODYN_SPEECH_MODEL").map(PathBuf::from);
    let all = || MODELS.iter().map(|name| folder.join(name)).collect();
    let paths: Vec<PathBuf> = named.map_or_else(all, |name| vec![folder.join(name)]);
    paths.into_iter().filter(|path| path.is_file()).collect()
}

/// The first number that this program prints after this text.
fn number(program: &str, arguments: &[&str], after: &str) -> Option<f64> {
    let out = Command::new(program).args(arguments).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let number = text.split_once(after)?.1.split_whitespace().next()?;
    number.trim_end_matches('.').parse().ok()
}

/// In MB: what this process holds (resident, and its macOS footprint), and what the whole
/// Mac has wired, because Metal keeps the weights there. 0 where the tool is not.
fn memory() -> [f64; 3] {
    let (pid, mb) = (std::process::id().to_string(), 1_048_576.0);
    let resident = number("ps", &["-o", "rss=", "-p", &pid], "").map(|kb| kb / 1024.0);
    let options = ["-f", "bytes", "--noCategories", "-p", &pid];
    let footprint = number("footprint", &options, "phys_footprint:").map(|bytes| bytes / mb);
    let page = number("vm_stat", &[], "page size of");
    let wired = number("vm_stat", &[], "Pages wired down:").zip(page);
    let wired = wired.map(|(pages, size)| pages * size / mb);
    [resident, footprint, wired].map(|found| found.unwrap_or(0.0))
}

fn seconds(work: impl FnOnce()) -> f64 {
    let start = Instant::now();
    work();
    start.elapsed().as_secs_f64()
}

/// Transcribes the set with one model, writes the report, and gives the word error rate.
/// ODYN_SPEECH_STATS names a file that gets one line of numbers for each load and recording.
fn measure(model: &Path, files: &[PathBuf]) -> f64 {
    let stem = model.file_stem().unwrap().to_string_lossy();
    let set = files[0].parent().unwrap().display();
    let mut engine = TranscribeCpp::new(model);
    let before = memory();
    let load = seconds(|| engine.load().unwrap());
    let loaded = memory();
    // scripts/speech-compare.sh sets this at build time, to measure a program that never ran.
    let build = option_env!("ODYN_SPEECH_BUILD").unwrap_or("as cargo built it");
    let mut report = format!("Model: {}\nRecordings: {set}\n", model.display());
    writeln!(report, "Build: {build}").unwrap();
    let backend = engine.backend().unwrap_or_default();
    writeln!(report, "Runs on: {backend}. Load: {load:.2} s\n").unwrap();

    let (mut total, mut sound, mut times) = (Errors::default(), 0.0, Vec::new());
    let mut stats = String::new();
    for file in files {
        let name = file.file_stem().unwrap().to_string_lossy();
        let said = std::fs::read_to_string(file.with_extension("txt"))
            .unwrap_or_else(|_| panic!("{name}.wav has no {name}.txt with what was said"));
        let samples = wav::read(file).unwrap().samples.len();
        let mut heard = String::new();
        let took = seconds(|| heard = engine.transcribe_file(file).unwrap());
        let errors = compare(&said, &heard);
        let length = samples as f64 / f64::from(SPEECH_RATE);
        let (wrong, words, rate) = (errors.wrong, errors.said, errors.rate() * 100.0);
        writeln!(report, "{name}  said:  {}\n    heard: {heard}", said.trim()).unwrap();
        let line = format!("{wrong} of {words} words wrong ({rate:.0}%)");
        writeln!(
            report,
            "    {line}, {length:.1} s of sound in {took:.2} s\n"
        )
        .unwrap();
        writeln!(
            stats,
            "file {stem} {name} {wrong} {words} {length:.2} {took:.3}"
        )
        .unwrap();
        total = total + errors;
        sound += length;
        times.push(took);
    }
    let used = memory();
    let (rate, wrong, words) = (total.rate() * 100.0, total.wrong, total.said);
    let line = format!("{rate:.1}% ({wrong} of {words} words)");
    writeln!(report, "Word error rate of the set: {line}").unwrap();
    let spent: f64 = times.iter().sum();
    times.sort_by(f64::total_cmp);
    let (median, worst) = (times[times.len() / 2], times[times.len() - 1]);
    let line = format!("median {median:.2} s, worst {worst:.2} s a recording");
    let speed = sound / spent;
    writeln!(
        report,
        "Time: {line}, {speed:.0} times as fast as the sound"
    )
    .unwrap();

    // The model comes back after an unload, and hears the same.
    let first = engine.transcribe_file(&files[0]).unwrap();
    engine.unload();
    assert!(!engine.is_loaded());
    // The system takes the memory back about 2 s after the unload. The comparison waits.
    let wait = var_os("ODYN_SPEECH_STATS").map_or(0, |_| 3);
    std::thread::sleep(Duration::from_secs(wait));
    let unloaded = memory();
    let again = seconds(|| engine.load().unwrap());
    assert_eq!(engine.transcribe_file(&files[0]).unwrap(), first);

    let line = format!("{again:.2} s, {wait} s after the unload");
    writeln!(report, "Load again in the same process: {line}").unwrap();
    writeln!(stats, "load {stem} {load:.3} {again:.3}").unwrap();
    let kinds = [
        "Resident memory",
        "Memory footprint",
        "Wired in the whole machine",
    ];
    for (kind, name) in kinds.iter().enumerate() {
        let [b, l, u, n] = [before, loaded, used, unloaded].map(|at| at[kind]);
        let line = format!("{b:.0} before the load, {l:.0} loaded, {u:.0} after the set");
        writeln!(report, "{name}, MB: {line}, {n:.0} unloaded").unwrap();
        writeln!(stats, "memory{kind} {stem} {b:.0} {l:.0} {u:.0} {n:.0}").unwrap();
    }

    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("speech-{stem}.txt"));
    std::fs::write(&path, &report).unwrap();
    println!("{report}\nThis report is in {}\n", path.display());
    if let Some(path) = var_os("ODYN_SPEECH_STATS") {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path);
        std::io::Write::write_all(&mut file.unwrap(), stats.as_bytes()).unwrap();
    }
    total.rate()
}

#[test]
fn the_spoken_commands_come_back_as_text() {
    let models = chosen();
    if models.is_empty() {
        eprintln!("SKIPPED: no speech model. Run scripts/fetch-model.sh.");
        return;
    }
    let files = fixtures();
    if files.is_empty() {
        eprintln!("SKIPPED: no recordings. Run scripts/speech-fixtures.sh.");
        return;
    }
    for model in &models {
        let rate = measure(model, &files);
        let name = model.display();
        assert!(
            rate < CEILING,
            "{name}: word error rate {:.1}%",
            rate * 100.0
        );
    }
}
