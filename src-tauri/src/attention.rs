//! Sends a system notification when a session begins to wait on the owner and Odyn's
//! window is not in front. Which wait is new, and the words, are in `odyn-core`.

use std::sync::{Mutex, PoisonError};

use odyn_core::attention::{self, Waits};
use odyn_core::status::Report;
use odyn_core::{Registry, SessionId};
use tauri::plugin::PermissionState;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_notification::NotificationExt;

/// The waits that the owner was told about, or that began while the window was in front.
#[derive(Default)]
pub struct Told(Mutex<Waits>);

impl Told {
    /// Takes each new status of a session, and notifies the owner once of each new wait.
    pub fn status(&self, app: &AppHandle, id: SessionId, status: Option<&Report>) {
        let mut waits = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(report) = status.filter(|_| waits.began(id, status)).cloned() else {
            return;
        };
        let app = app.clone();
        // The registry is locked while it reports a status, so the names are read later.
        std::thread::spawn(move || notify(&app, id, &report));
    }
}

fn in_front(app: &AppHandle) -> bool {
    let focused = |window: &WebviewWindow| window.is_focused().unwrap_or(false);
    app.webview_windows().values().any(focused)
}

fn notify(app: &AppHandle, id: SessionId, report: &Report) {
    if in_front(app) {
        return;
    }
    let registry = app.state::<Registry>();
    let Some(info) = registry.info(id) else {
        return;
    };
    let Some(project) = registry.project(info.project) else {
        return;
    };
    let words = attention::words(&info.name, &project.name, report);
    let notifier = app.notification();
    // The plugin never asks on a desktop: there the system asks the owner itself.
    let allowed = match notifier.permission_state() {
        Ok(PermissionState::Granted) => true,
        _ => matches!(notifier.request_permission(), Ok(PermissionState::Granted)),
    };
    let shown = notifier.builder().title(words.title).body(words.body);
    if let Some(error) = allowed.then(|| shown.show().err()).flatten() {
        eprintln!("Odyn could not send a notification: {error}");
    }
}
