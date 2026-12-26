//! Partie système d'Infinite Downloader. L'interface est dans `/src`.

mod analyze;
mod app_update;
mod assemble;
mod drop;
mod encoders;
mod engines;
mod failure;
mod http;
mod local;
mod locales;
mod media;
mod moved;
mod names;
mod notify;
mod pace;
mod playlist;
mod probe;
mod process;
mod progress;
mod queue;
mod rules;
mod settings;
mod store;
mod subtitles;
mod task;
mod update;
mod vimeo;

use tauri::{Manager, RunEvent};
use tauri_plugin_window_state::StateFlags;

pub fn run() {
    let context = tauri::generate_context!();
    moved::adopt(&context.config().identifier);

    // La visibilité est exclue : c'est l'interface qui montre la fenêtre une fois prête.
    let window_state =
        tauri_plugin_window_state::Builder::new().with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED).build();

    tauri::Builder::default()
        // Doit rester le premier : relancer l'app ramène la fenêtre déjà ouverte.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(window_state)
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle();
            app.manage(settings::Current::load(handle)?);
            app.manage(app_update::Found::default());
            app.manage(analyze::Reading::default());
            app.manage(playlist::Checking::default());
            app.manage(pace::Pace::open(app.path().app_data_dir()?.join("youtube-pause.json")));
            app.manage(queue::Queue::open(&app.path().app_data_dir()?.join("downloads.db"))?);
            if let Some(window) = app.get_webview_window("main") {
                drop::listen(handle, &window);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_update::check_app_update,
            app_update::install_app_update,
            settings::load_settings,
            settings::save_settings,
            engines::engine_status,
            encoders::converters,
            local::read_files,
            locales::language,
            pace::youtube_pause,
            pace::retry_youtube,
            playlist::read_playlist,
            playlist::download_playlist,
            playlist::followed_playlists,
            playlist::follow_playlist,
            playlist::check_playlists,
            playlist::download_news,
            playlist::open_playlist,
            update::update_engine,
            analyze::read_link,
            analyze::cancel_reading,
            queue::list_downloads,
            queue::already_downloaded,
            queue::add_download,
            queue::pause_downloads,
            queue::resume_downloads,
            queue::remove_download,
            queue::play_download,
            queue::show_download,
        ])
        .build(context)
        .expect("impossible de démarrer Infinite Downloader")
        .run(|app, event| match event {
            // Reprend ce que la dernière fermeture a interrompu.
            RunEvent::Ready => {
                engines::purge_cookies(app);
                analyze::purge_infos(app);
                app.state::<queue::Queue>().pump(app);
                update::start(app);
                playlist::start(app);
            }
            RunEvent::Exit => {
                app.state::<queue::Queue>().close();
                engines::purge_cookies(app);
                analyze::purge_infos(app);
            }
            _ => {}
        });
}
