//! Where the speech tests find the models and the recordings. Neither is in the repository.

use std::env::var_os;
use std::path::{Path, PathBuf};

/// The two models of the trial, as files in Odyn's `models` folder.
const MODELS: [&str; 2] = [
    "moonshine-streaming-medium-Q8_0.gguf",
    "parakeet-tdt-0.6b-v2-Q8_0.gguf",
];
/// The folder `models` in Odyn's data folder, as Tauri places it.
pub fn models() -> Option<PathBuf> {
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
pub fn fixtures() -> Vec<PathBuf> {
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
pub fn chosen() -> Vec<PathBuf> {
    let folder = models().unwrap_or_default();
    let named = var_os("ODYN_SPEECH_MODEL").map(PathBuf::from);
    let all = || MODELS.iter().map(|name| folder.join(name)).collect();
    let paths: Vec<PathBuf> = named.map_or_else(all, |name| vec![folder.join(name)]);
    paths.into_iter().filter(|path| path.is_file()).collect()
}
