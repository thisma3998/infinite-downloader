//! Textes de la partie système, dans la langue choisie. Ceux de l'interface sont dans `src/locales`.
//!
//! Ajouter une langue : copier `en.rs`, le traduire, puis compléter `Language`. Le compilateur refuse
//! une traduction incomplète.

mod en;
mod fr;

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};
use tauri::State;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

use crate::settings::Current;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Fr,
    En,
}

/// Réglage de l'utilisateur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// La langue de Windows, ou l'anglais si l'app ne la parle pas.
    #[default]
    System,
    Fr,
    En,
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Textes dans la langue en cours.
pub fn t() -> &'static Messages {
    match current() {
        Language::Fr => &fr::MESSAGES,
        Language::En => &en::MESSAGES,
    }
}

fn current() -> Language {
    if CURRENT.load(Ordering::Relaxed) == 0 {
        Language::Fr
    } else {
        Language::En
    }
}

pub fn apply(choice: Choice) {
    let language = match choice {
        Choice::Fr => Language::Fr,
        Choice::En => Language::En,
        Choice::System => of_windows(unsafe { GetUserDefaultUILanguage() }),
    };
    CURRENT.store(u8::from(language == Language::En), Ordering::Relaxed);
}

/// Les dix premiers bits donnent la langue, sans le pays.
fn of_windows(id: u16) -> Language {
    const FRENCH: u16 = 0x0c;
    if id & 0x3ff == FRENCH {
        Language::Fr
    } else {
        Language::En
    }
}

/// L'interface suit la même langue que les notifications et les erreurs.
#[tauri::command]
pub fn language(settings: State<Current>) -> Language {
    apply(settings.get().language);
    current()
}

pub struct Messages {
    // Réponses des sites et des moteurs
    pub bot_check: &'static str,
    pub age_limit: &'static str,
    pub members_only: &'static str,
    pub private_video: &'static str,
    pub needs_account: &'static str,
    pub no_firefox: &'static str,
    pub bad_cookies: &'static str,
    pub missing_cookies: &'static str,
    pub drm: &'static str,
    pub wrong_country: &'static str,
    pub format_gone: &'static str,
    pub disk_full: &'static str,
    pub write_refused: &'static str,
    pub not_aired: &'static str,
    pub live_now: &'static str,
    pub too_many: &'static str,
    pub offline: &'static str,
    pub not_found: &'static str,
    pub forbidden: &'static str,
    pub stopped_silently: &'static str,
    pub engine_error: fn(&str) -> String,
    pub engine_unreadable: &'static str,
    pub engine_wont_start: fn(&str) -> String,
    pub link_unsupported: &'static str,
    pub no_format: &'static str,
    pub untitled: &'static str,
    // Vimeo
    pub vimeo_incomplete: &'static str,
    pub vimeo_restricted: &'static str,
    pub vimeo_list_restricted: &'static str,
    pub vimeo_not_found: &'static str,
    pub vimeo_code: fn(u16) -> String,
    pub vimeo_offline: &'static str,
    pub vimeo_unreadable: &'static str,
    pub vimeo_no_stream: &'static str,
    pub vimeo_title: &'static str,
    // Playlists
    pub playlist_unsupported: &'static str,
    pub playlist_private: &'static str,
    pub playlist_unavailable: &'static str,
    pub playlist_missing: &'static str,
    pub private_title: &'static str,
    pub deleted_title: &'static str,
    pub video_number: fn(usize) -> String,
    pub news_started: fn(usize) -> String,
    pub various_artists: &'static str,
    // File d'attente et notifications
    pub invalid_request: &'static str,
    pub file_ready: &'static str,
    pub conversion_stopped: &'static str,
    pub download_stopped: &'static str,
    pub job_failed: fn(&str, &str) -> String,
    pub pause_title: &'static str,
    pub pause_text: &'static str,
    pub files_ready: fn(usize) -> String,
    pub with_errors: fn(&str, usize) -> String,
    pub cannot_move: fn(&str) -> String,
    pub file_missing: &'static str,
    pub folder_missing: &'static str,
    // Déroulement d'un téléchargement
    pub folder_unreachable: fn(&str) -> String,
    pub no_rule: &'static str,
    pub no_sound: &'static str,
    pub no_image: &'static str,
    pub files_missing: &'static str,
    pub cannot_write: &'static str,
    pub cannot_write_because: fn(&str) -> String,
    pub nothing_to_convert: &'static str,
    pub source_unreadable: &'static str,
    pub download_unreadable: &'static str,
    pub infos_unwritable: fn(&str) -> String,
    pub no_encoder: &'static str,
    pub conversion_silent: &'static str,
    pub conversion_failed: fn(&str) -> String,
    pub note_no_cover: &'static str,
    pub note_no_subtitles_in_clip: &'static str,
    pub note_no_subtitles: &'static str,
    pub note_image_subtitles: &'static str,
    pub note_processor: &'static str,
    // Description d'un format
    pub original_codec: &'static str,
    pub original_codecs: &'static str,
    pub original_sound: &'static str,
    pub best_quality: &'static str,
    pub up_to: fn(u32) -> String,
    pub both_codecs: fn(&str, &str) -> String,
    pub without_sound: &'static str,
    pub audio_only: &'static str,
    // Noms de fichiers
    pub default_name: &'static str,
    pub clip_mark: &'static str,
    pub chapter: fn(usize) -> String,
    // Réglages et moteurs
    pub too_many_presets: fn(usize) -> String,
    pub preset_name: &'static str,
    pub role_ytdlp: &'static str,
    pub role_deno: &'static str,
    pub role_ffmpeg: &'static str,
    pub wont_start: fn(&str) -> String,
    pub wont_work: fn(&str) -> String,
    pub version_unreadable: &'static str,
    // Mises à jour
    pub update_offline: &'static str,
    pub update_unexpected: &'static str,
    pub app_folder_missing: &'static str,
    pub write_failed: fn(&str) -> String,
    pub engine_not_installed: fn(&str) -> String,
    pub engine_damaged: &'static str,
    pub engine_unopened: &'static str,
    pub engine_rejected: &'static str,
    pub engine_cut: &'static str,
    pub app_update_none: &'static str,
    pub app_update_failed: fn(&str) -> String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_languages() {
        // France, Canada, États-Unis, Allemagne.
        assert_eq!([0x040c, 0x0c0c, 0x0409, 0x0407].map(of_windows), [Language::Fr, Language::Fr, Language::En, Language::En]);
    }

    #[test]
    fn plurals() {
        assert_eq!((fr::MESSAGES.files_ready)(0), "0 fichier prêt");
        assert_eq!((en::MESSAGES.files_ready)(0), "0 files ready");
        assert_eq!((en::MESSAGES.files_ready)(1), "1 file ready");
        assert_eq!((en::MESSAGES.news_started)(3), "Downloading 3 new videos");
    }
}
