mod folder;
mod project;
mod pty;

use odyn_core::Registry;
use tauri::{Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Registry::default())
        .invoke_handler(tauri::generate_handler![
            folder::pick_folder,
            project::project_add,
            project::project_list,
            project::project_rename,
            project::project_remove,
            pty::pty_start,
            pty::pty_restart,
            pty::pty_list,
            pty::pty_rename,
            pty::pty_write,
            pty::pty_send,
            pty::pty_drop,
            pty::pty_resize,
            pty::pty_stop
        ])
        // Odyn has one window, so a closed window ends every session.
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                window.state::<Registry>().close_all();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        // Tauri exits the process without dropping its state, so stop here too.
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Registry>().close_all();
            }
        });
}
