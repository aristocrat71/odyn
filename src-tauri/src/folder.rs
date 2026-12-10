//! The system folder picker. The page gets no other access to dialogs.

use std::path::Path;

use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Asks the owner for a folder, starting in `start`. Returns null when the owner cancels.
#[tauri::command]
pub async fn pick_folder(
    app: AppHandle,
    window: WebviewWindow,
    start: Option<String>,
) -> Option<String> {
    let mut dialog = app.dialog().file().set_parent(&window);
    if let Some(start) = start.filter(|start| Path::new(start).is_dir()) {
        dialog = dialog.set_directory(start);
    }
    let folder = dialog.blocking_pick_folder()?.into_path().ok()?;
    Some(folder.to_string_lossy().into_owned())
}
