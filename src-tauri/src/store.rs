//! Where the projects and sessions are saved, and the commands about a store problem.
//! The file and its rules are in `odyn-core`.

use odyn_core::{Registry, Store, StoreProblem};
use tauri::{App, Emitter, Manager, State};

/// The store file's name, in the app's data folder.
const FILE: &str = "store.json";
/// The event that tells the page a new store problem, or null when it is over.
const PROBLEM: &str = "store-problem";

/// Loads the saved projects and sessions. Every session is stopped: none starts by itself.
pub fn open(app: &App) -> tauri::Result<Registry> {
    let folder = app.path().app_data_dir()?;
    let registry = Registry::open(Store::new(folder.join(FILE)));
    let handle = app.handle().clone();
    registry.watch_store(move |problem| {
        let _ = handle.emit(PROBLEM, problem);
    });
    Ok(registry)
}

/// Why nothing is saved now, or null.
#[tauri::command]
pub fn store_problem(registry: State<Registry>) -> Option<StoreProblem> {
    registry.store_problem()
}

/// Renames a store file that cannot be read, so Odyn saves again. Gives the file's new path.
#[tauri::command]
pub fn store_set_aside(registry: State<Registry>) -> Result<String, String> {
    let aside = registry.set_store_aside();
    let aside = aside.map_err(|error| format!("The file could not be set aside: {error}"))?;
    Ok(aside.display().to_string())
}
