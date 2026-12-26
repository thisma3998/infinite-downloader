//! Mise à jour de l'app elle-même, depuis les publications du dépôt GitHub.
//!
//! L'adresse et la clé publique sont dans `tauri.conf.json`. Le fichier téléchargé doit être signé avec la
//! clé privée correspondante : sinon il est refusé. Rien ne s'installe sans un clic de l'utilisateur.
//! yt-dlp a sa propre mise à jour, dans `update.rs`.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{engines, locales::t, queue::Queue};

/// Mise à jour trouvée, gardée jusqu'au clic.
#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct Available {
    version: String,
}

#[tauri::command]
pub async fn check_app_update(app: AppHandle) -> Result<Option<Available>, String> {
    let handle = app.clone();
    // L'installateur remplace l'app : on arrête les moteurs avant. Les téléchargements reprendront ensuite.
    let updater = app.updater_builder().on_before_exit(move || {
        handle.state::<Queue>().close();
        engines::purge_cookies(&handle);
    });
    let updater = updater.build().map_err(|e| (t().app_update_failed)(&e.to_string()))?;
    let update = updater.check().await.map_err(|error| {
        eprintln!("mise à jour de l'app : {error}");
        t().update_offline.to_owned()
    })?;
    let available = update.as_ref().map(|u| Available { version: u.version.clone() });
    *app.state::<Found>().0.lock().unwrap_or_else(|e| e.into_inner()) = update;
    Ok(available)
}

/// Télécharge, vérifie la signature, puis lance l'installateur. L'app se ferme et se rouvre toute seule.
#[tauri::command]
pub async fn install_app_update(app: AppHandle) -> Result<(), String> {
    let update = app.state::<Found>().0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let update = update.ok_or(t().app_update_none)?;
    let (mut done, mut shown) = (0, 0);
    let progress = |chunk: usize, total: Option<u64>| {
        done += chunk as u64;
        let percent = total.filter(|t| *t > 0).map_or(0, |total| done * 100 / total);
        if percent > shown {
            shown = percent;
            let _ = app.emit("app-update-progress", percent);
        }
    };
    update.download_and_install(progress, || {}).await.map_err(|e| (t().app_update_failed)(&e.to_string()))
}
