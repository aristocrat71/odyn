mod attention;
mod folder;
mod hooks;
mod hotkey;
mod mic;
mod notify;
mod project;
mod pty;
mod speech;
mod store;

use odyn_core::Registry;
use tauri::{Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            app.manage(store::open(app)?);
            app.manage(hooks::install(app));
            app.manage(mic::Mic::default());
            app.manage(speech::voice());
            speech::rest_when_idle(app.handle());
            app.manage(hotkey::take(app.handle()));
            notify::listen(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            folder::pick_folder,
            hotkey::hotkey_info,
            hotkey::window_front,
            mic::mic_start,
            mic::mic_stop,
            project::project_add,
            project::project_list,
            project::project_rename,
            project::project_remove,
            pty::pty_start,
            pty::pty_restart,
            pty::pty_resume,
            pty::pty_list,
            pty::pty_rename,
            pty::pty_write,
            pty::pty_send,
            pty::pty_drop,
            pty::pty_resize,
            pty::pty_stop,
            pty::pty_closed,
            pty::pty_reopen,
            pty::pty_stop_all,
            store::store_problem,
            store::store_set_aside
        ])
        // Odyn has one window, so a closed window stops every program.
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                window.state::<Registry>().stop_all();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        // Tauri exits the process without dropping its state, so stop here too.
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Registry>().stop_all();
                hotkey::release(app);
            }
        });
}
