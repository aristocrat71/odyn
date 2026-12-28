mod attention;
mod control;
mod conversations;
mod folder;
mod hooks;
mod image;
#[cfg(target_os = "macos")]
mod menu;
mod notify;
mod project;
mod pty;
mod store;

use odyn_core::Registry;
use tauri::{Manager, PhysicalPosition, PhysicalSize, RunEvent, WebviewWindow, WindowEvent};

const SCREEN_SHARE: f64 = 0.8;

// The window starts hidden, so it shows once, already at its size.
fn fit_to_screen(window: &WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.current_monitor()? {
        let area = monitor.work_area();
        let width = (area.size.width as f64 * SCREEN_SHARE) as u32;
        let height = (area.size.height as f64 * SCREEN_SHARE) as u32;
        window.set_size(PhysicalSize::new(width, height))?;
        let x = area.position.x + ((area.size.width - width) / 2) as i32;
        let y = area.position.y + ((area.size.height - height) / 2) as i32;
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    window.show()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(menu::bar);
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            app.manage(store::open(app)?);
            app.manage(hooks::install(app));
            app.manage(odyn_core::conversations::Conversations::default());
            notify::listen(app);
            control::listen(app);
            if let Some(window) = app.get_webview_window("main") {
                fit_to_screen(&window)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            control::agent_born,
            conversations::conversations_list,
            folder::pick_folder,
            image::image_save,
            project::project_add,
            project::project_list,
            project::project_master,
            project::models_get,
            project::models_set,
            project::project_rename,
            project::project_remove,
            pty::pty_start,
            pty::shell_start,
            pty::pty_restart,
            pty::pty_resume,
            pty::pty_relaunch_master,
            control::master_handoff,
            pty::pty_list,
            pty::pty_rename,
            pty::pty_write,
            pty::pty_send,
            pty::pty_paste,
            pty::pty_drop,
            pty::pty_resize,
            pty::pty_close_agent,
            pty::pty_stop,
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
            }
        });
}
