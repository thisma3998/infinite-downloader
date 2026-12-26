//! Notifications Windows, seulement quand l'utilisateur regarde ailleurs.

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::settings::Current;

pub fn show(app: &AppHandle, title: &str, text: &str) {
    let focused = app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
    if focused || !app.state::<Current>().get().notify {
        return;
    }
    if let Err(error) = app.notification().builder().title(title).body(text).show() {
        eprintln!("notification : {error}");
    }
}
