//! Tauri commands for the projects. The projects and their rules are in `odyn-core`.

use std::path::Path;

use odyn_core::models::Models;
use odyn_core::{Project, ProjectId, Registry};
use tauri::State;

use crate::hooks::Launcher;

/// Adds `folder` as a project. A folder that is already a project gives that project.
#[tauri::command]
pub fn project_add(registry: State<Registry>, folder: String) -> Result<Project, String> {
    let folder = Path::new(&folder);
    if !folder.is_dir() {
        return Err(format!("The folder {} does not exist.", folder.display()));
    }
    Ok(registry.add_project(folder))
}

/// The projects, in the order of their tabs.
#[tauri::command]
pub fn project_list(registry: State<Registry>) -> Vec<Project> {
    registry.projects()
}

/// The owner's model and effort for the master and for each kind of task.
#[tauri::command]
pub fn models_get(registry: State<Registry>) -> Models {
    registry.models()
}

/// Saves the models, and writes the master's instructions again. A running master gets
/// the new task rules through its notice, and its own model at its next start.
#[tauri::command]
pub fn models_set(
    registry: State<Registry>,
    launcher: State<Launcher>,
    models: Models,
) -> Result<Models, String> {
    let saved = registry.set_models(&models)?;
    let written = launcher.write_instructions(&saved);
    written.map_err(|error| {
        format!("Odyn saved the models, but could not write the master's instructions: {error}")
    })?;
    Ok(saved)
}

/// The Master project, the first tab. Null when Odyn has no master agent.
#[tauri::command]
pub fn project_master(registry: State<Registry>) -> Option<ProjectId> {
    registry.master_project()
}

/// Renames a project. An error is a sentence for the owner.
#[tauri::command]
pub fn project_rename(
    registry: State<Registry>,
    id: ProjectId,
    name: String,
) -> Result<Project, String> {
    let renamed = registry.rename_project(id, &name);
    renamed.map_err(|refused| refused.to_string())
}

/// Removes a project. With sessions in it, this fails unless `close_sessions` is set.
#[tauri::command]
pub fn project_remove(
    registry: State<Registry>,
    id: ProjectId,
    close_sessions: bool,
) -> Result<(), String> {
    let removed = registry.remove_project(id, close_sessions);
    removed.map(drop).map_err(|refused| refused.to_string())
}
